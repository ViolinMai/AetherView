#include <mupdf/fitz.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    fz_context *ctx;
    fz_document *doc;
    int page_count;
} AetherMuHandle;

typedef struct {
    int level;
    int page_index;
    char *title;
} AetherMuOutlineItem;

typedef struct {
    float x0;
    float y0;
    float x1;
    float y1;
} AetherMuHitBox;

typedef struct {
    AetherMuOutlineItem *items;
    size_t count;
    size_t cap;
    size_t limit;
} OutlineVec;

static void outline_vec_push(OutlineVec *vec, int level, int page_index, const char *title) {
    if (vec->count >= vec->limit) {
        return;
    }
    if (vec->count == vec->cap) {
        size_t next_cap = vec->cap == 0 ? 64 : vec->cap * 2;
        if (next_cap > vec->limit) {
            next_cap = vec->limit;
        }
        AetherMuOutlineItem *next =
            (AetherMuOutlineItem *)realloc(vec->items, next_cap * sizeof(AetherMuOutlineItem));
        if (!next) {
            return;
        }
        vec->items = next;
        vec->cap = next_cap;
    }
    const char *src = title ? title : "";
    size_t len = strlen(src);
    char *copy = (char *)malloc(len + 1);
    if (!copy) {
        return;
    }
    memcpy(copy, src, len + 1);

    vec->items[vec->count].level = level;
    vec->items[vec->count].page_index = page_index;
    vec->items[vec->count].title = copy;
    vec->count++;
}

static void walk_outline(fz_context *ctx, fz_document *doc, fz_outline *node, int level, OutlineVec *vec) {
    fz_outline *cur = node;
    while (cur && vec->count < vec->limit) {
        volatile int page_idx = -1;
        fz_var(cur);
        fz_try(ctx) {
            fz_location loc = cur->page;
            if (loc.page >= 0) {
                page_idx = fz_page_number_from_location(ctx, doc, loc);
            } else if (cur->uri) {
                float xp = 0.0f, yp = 0.0f;
                fz_location resolved = fz_resolve_link(ctx, doc, cur->uri, &xp, &yp);
                if (resolved.page >= 0) {
                    page_idx = fz_page_number_from_location(ctx, doc, resolved);
                }
            }
        }
        fz_catch(ctx) {
            page_idx = -1;
        }

        if (cur->title || page_idx >= 0) {
            outline_vec_push(vec, level, (int)page_idx, cur->title ? cur->title : "");
        }
        if (cur->down) {
            walk_outline(ctx, doc, cur->down, level + 1, vec);
        }
        cur = cur->next;
    }
}

AetherMuHandle *aether_mu_open(const char *path, size_t max_store_bytes) {
    if (!path) {
        return NULL;
    }
    size_t store = max_store_bytes > 0 ? max_store_bytes : (64u * 1024u * 1024u);
    fz_context *ctx = fz_new_context(NULL, NULL, store);
    if (!ctx) {
        return NULL;
    }

    fz_document *doc = NULL;
    int page_count = 0;

    fz_try(ctx) {
        fz_register_document_handlers(ctx);
        doc = fz_open_document(ctx, path);
        if (fz_is_document_reflowable(ctx, doc)) {
            fz_layout_document(ctx, doc, 595.0f, 842.0f, 13.0f);
        }
        page_count = fz_count_pages(ctx, doc);
    }
    fz_catch(ctx) {
        if (doc) {
            fz_drop_document(ctx, doc);
        }
        fz_drop_context(ctx);
        return NULL;
    }

    if (page_count <= 0) {
        fz_drop_document(ctx, doc);
        fz_drop_context(ctx);
        return NULL;
    }

    AetherMuHandle *handle = (AetherMuHandle *)malloc(sizeof(AetherMuHandle));
    if (!handle) {
        fz_drop_document(ctx, doc);
        fz_drop_context(ctx);
        return NULL;
    }
    handle->ctx = ctx;
    handle->doc = doc;
    handle->page_count = page_count;
    return handle;
}

void aether_mu_close(AetherMuHandle *h) {
    if (!h) {
        return;
    }
    if (h->doc) {
        fz_drop_document(h->ctx, h->doc);
    }
    if (h->ctx) {
        fz_drop_context(h->ctx);
    }
    free(h);
}

int aether_mu_page_count(const AetherMuHandle *h) {
    if (!h) {
        return 0;
    }
    return h->page_count;
}

int aether_mu_page_size(AetherMuHandle *h, int page_index, float *out_w, float *out_h) {
    if (!h || !out_w || !out_h || page_index < 0 || page_index >= h->page_count) {
        return -1;
    }
    fz_context *ctx = h->ctx;
    fz_page *page = NULL;
    int rc = 0;

    fz_var(page);
    fz_try(ctx) {
        page = fz_load_page(ctx, h->doc, page_index);
        fz_rect bounds = fz_bound_page(ctx, page);
        float w = bounds.x1 - bounds.x0;
        float h_pt = bounds.y1 - bounds.y0;
        *out_w = w > 1.0f ? w : 595.0f;
        *out_h = h_pt > 1.0f ? h_pt : 842.0f;
    }
    fz_always(ctx) {
        if (page) {
            fz_drop_page(ctx, page);
        }
    }
    fz_catch(ctx) {
        rc = -1;
    }
    return rc;
}

int aether_mu_render_page_rgba(
    AetherMuHandle *h,
    int page_index,
    float dpi,
    int rotation_deg,
    int max_edge_px,
    uint32_t *out_w,
    uint32_t *out_h,
    uint8_t **out_rgba,
    size_t *out_len
) {
    if (!h || !out_w || !out_h || !out_rgba || !out_len) {
        return -1;
    }
    if (page_index < 0 || page_index >= h->page_count) {
        return -1;
    }

    *out_w = 0;
    *out_h = 0;
    *out_rgba = NULL;
    *out_len = 0;

    if (dpi < 12.0f) dpi = 12.0f;
    if (dpi > 600.0f) dpi = 600.0f;
    if (max_edge_px < 64) max_edge_px = 64;

    fz_context *ctx = h->ctx;
    fz_page *page = NULL;
    fz_pixmap *pix = NULL;
    fz_device *dev = NULL;
    uint8_t *buf = NULL;
    int rc = 0;

    fz_var(page);
    fz_var(pix);
    fz_var(dev);
    fz_var(buf);

    fz_try(ctx) {
        page = fz_load_page(ctx, h->doc, page_index);
        fz_rect bounds = fz_bound_page(ctx, page);
        float pw = bounds.x1 - bounds.x0;
        float ph = bounds.y1 - bounds.y0;
        if (pw < 1.0f) pw = 1.0f;
        if (ph < 1.0f) ph = 1.0f;

        float scale = dpi / 72.0f;
        float max_scaled = (pw > ph ? pw : ph) * scale;
        if (max_scaled > (float)max_edge_px) {
            scale *= (float)max_edge_px / max_scaled;
        }

        fz_matrix ctm = fz_scale(scale, scale);
        int rot = rotation_deg % 360;
        if (rot < 0) rot += 360;
        if (rot != 0) {
            ctm = fz_pre_rotate(ctm, (float)rot);
        }

        fz_rect transformed = fz_transform_rect(bounds, ctm);
        fz_irect bbox = fz_round_rect(transformed);
        int bw = bbox.x1 - bbox.x0;
        int bh = bbox.y1 - bbox.y0;
        if (bw < 1 || bh < 1) {
            fz_throw(ctx, FZ_ERROR_GENERIC, "Empty page bounding box");
        }

        pix = fz_new_pixmap_with_bbox(ctx, fz_device_rgb(ctx), bbox, NULL, 1);
        /* Clear to opaque white paper background before drawing PDF page content. */
        fz_clear_pixmap_with_value(ctx, pix, 0xff);

        dev = fz_new_draw_device(ctx, fz_identity, pix);
        fz_run_page(ctx, page, dev, ctm, NULL);
        fz_close_device(ctx, dev);
        fz_drop_device(ctx, dev);
        dev = NULL;

        int w = fz_pixmap_width(ctx, pix);
        int ht = fz_pixmap_height(ctx, pix);
        int stride = fz_pixmap_stride(ctx, pix);
        unsigned char *samples = fz_pixmap_samples(ctx, pix);

        size_t row_bytes = (size_t)w * 4u;
        size_t total = row_bytes * (size_t)ht;
        buf = (uint8_t *)malloc(total);
        if (!buf) {
            fz_throw(ctx, FZ_ERROR_GENERIC, "Out of memory allocating RGBA buffer");
        }

        if (stride == (int)row_bytes) {
            memcpy(buf, samples, total);
        } else {
            for (int y = 0; y < ht; y++) {
                memcpy(buf + (size_t)y * row_bytes, samples + (size_t)y * (size_t)stride, row_bytes);
            }
        }

        *out_w = (uint32_t)w;
        *out_h = (uint32_t)ht;
        *out_rgba = buf;
        *out_len = total;
        buf = NULL;
    }
    fz_always(ctx) {
        if (dev) {
            fz_drop_device(ctx, dev);
        }
        if (pix) {
            fz_drop_pixmap(ctx, pix);
        }
        if (page) {
            fz_drop_page(ctx, page);
        }
        if (buf) {
            free(buf);
        }
    }
    fz_catch(ctx) {
        rc = -1;
    }

    return rc;
}

void aether_mu_free_buffer(uint8_t *ptr) {
    if (ptr) {
        free(ptr);
    }
}

int aether_mu_load_outline(
    AetherMuHandle *h,
    AetherMuOutlineItem **out_items,
    size_t *out_count
) {
    if (!h || !out_items || !out_count) {
        return -1;
    }
    *out_items = NULL;
    *out_count = 0;

    fz_context *ctx = h->ctx;
    fz_outline *outline = NULL;
    OutlineVec vec = {0};
    vec.limit = 20000;
    int rc = 0;

    fz_var(outline);
    fz_try(ctx) {
        outline = fz_load_outline(ctx, h->doc);
        if (outline) {
            walk_outline(ctx, h->doc, outline, 0, &vec);
        }
        *out_items = vec.items;
        *out_count = vec.count;
    }
    fz_always(ctx) {
        if (outline) {
            fz_drop_outline(ctx, outline);
        }
    }
    fz_catch(ctx) {
        if (vec.items) {
            for (size_t i = 0; i < vec.count; i++) {
                free(vec.items[i].title);
            }
            free(vec.items);
        }
        *out_items = NULL;
        *out_count = 0;
        rc = -1;
    }

    return rc;
}

void aether_mu_free_outline(AetherMuOutlineItem *items, size_t count) {
    if (!items) {
        return;
    }
    for (size_t i = 0; i < count; i++) {
        free(items[i].title);
    }
    free(items);
}

int aether_mu_search_page(
    AetherMuHandle *h,
    int page_index,
    const char *needle,
    AetherMuHitBox *out_boxes,
    int max_boxes
) {
    if (!h || !needle || needle[0] == '\0' || !out_boxes || max_boxes <= 0) {
        return 0;
    }
    if (page_index < 0 || page_index >= h->page_count) {
        return 0;
    }

    fz_context *ctx = h->ctx;
    fz_page *page = NULL;
    fz_quad *quads = (fz_quad *)malloc((size_t)max_boxes * sizeof(fz_quad));
    if (!quads) {
        return 0;
    }

    volatile int hits = 0;
    fz_var(page);
    fz_try(ctx) {
        page = fz_load_page(ctx, h->doc, page_index);
        fz_rect bounds = fz_bound_page(ctx, page);
        float pw = bounds.x1 - bounds.x0;
        float ph = bounds.y1 - bounds.y0;
        if (pw < 1.0f) pw = 1.0f;
        if (ph < 1.0f) ph = 1.0f;

        int found = fz_search_page_number(ctx, h->doc, page_index, needle, NULL, quads, max_boxes);
        if (found > max_boxes) found = max_boxes;
        int local_hits = 0;
        for (int i = 0; i < found; i++) {
            fz_rect r = fz_rect_from_quad(quads[i]);
            float nx0 = (r.x0 - bounds.x0) / pw;
            float ny0 = (r.y0 - bounds.y0) / ph;
            float nx1 = (r.x1 - bounds.x0) / pw;
            float ny1 = (r.y1 - bounds.y0) / ph;
            if (nx0 < 0.0f) nx0 = 0.0f;
            if (ny0 < 0.0f) ny0 = 0.0f;
            if (nx1 > 1.0f) nx1 = 1.0f;
            if (ny1 > 1.0f) ny1 = 1.0f;
            out_boxes[local_hits].x0 = nx0;
            out_boxes[local_hits].y0 = ny0;
            out_boxes[local_hits].x1 = nx1;
            out_boxes[local_hits].y1 = ny1;
            local_hits++;
        }
        hits = local_hits;
    }
    fz_always(ctx) {
        if (page) {
            fz_drop_page(ctx, page);
        }
    }
    fz_catch(ctx) {
        hits = 0;
    }

    free(quads);
    return (int)hits;
}
