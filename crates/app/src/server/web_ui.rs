pub const INDEX_HTML: &str = r##"<!DOCTYPE html>
<html lang="en" dir="ltr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1,user-scalable=no,viewport-fit=cover">
<meta name="theme-color" content="#000000">
<meta name="apple-mobile-web-app-capable" content="yes">
<meta name="mobile-web-app-capable" content="yes">
<meta name="apple-mobile-web-app-status-bar-style" content="black-translucent">
<title>AetherView Reader</title>
<style>
:root{color-scheme:dark;--bg:#000;--side:#18181b;--card:#242428;--hover:#303034;--sel:#404046;--text:#fff;--muted:#94949a;--accent:#0a84ff;--green:#30d158;--orange:#ff9f0a;--r:12px}
*{box-sizing:border-box;-webkit-tap-highlight-color:transparent}
html,body{margin:0;padding:0;background:var(--bg);color:var(--text);font-family:-apple-system,BlinkMacSystemFont,"SF Pro Display","Segoe UI",Roboto,sans-serif;min-height:100vh;direction:ltr;overflow-x:clip}
body.pseudo-fs{overflow:hidden}
a{color:inherit;text-decoration:none}
button{font:inherit;color:inherit;background:none;border:0;cursor:pointer}
.app{display:flex;min-height:100vh}
.side{width:248px;flex-shrink:0;padding:20px 14px;background:var(--side);border-right:1px solid #2c2c30;position:fixed;top:0;left:0;bottom:0;height:100dvh;overflow-y:auto;display:flex;flex-direction:column;gap:14px;z-index:25}
.brand{font-size:26px;font-weight:700;padding:0 8px;letter-spacing:-.02em}
.sec-switch{display:flex;gap:4px;background:var(--card);border-radius:var(--r);padding:4px}
.sec-switch button{flex:1;padding:7px 8px;border-radius:8px;font-size:13px;font-weight:600;color:var(--muted)}
.sec-switch button.active{background:var(--sel);color:var(--text)}
.group{background:var(--card);border-radius:var(--r);padding:4px;display:flex;flex-direction:column;gap:2px}
.nav{display:flex;align-items:center;justify-content:space-between;gap:10px;padding:11px 13px;border-radius:9px;font-size:15px;font-weight:500;text-align:left;width:100%}
.nav:hover{background:var(--hover)}
.nav.active{background:var(--sel);font-weight:600}
.nav-cnt{font-size:12px;color:var(--muted)}
.main-wrap{flex:1;margin-left:248px;position:relative;min-width:0;overflow:hidden;background:var(--bg)}
.home-bg-layer{position:fixed;left:248px;right:0;top:0;bottom:0;pointer-events:none;z-index:0;background-position:center;background-repeat:no-repeat;display:none}
.home-bg-dim{position:absolute;inset:0;background:rgba(0,0,0,.55)}
.main{position:relative;z-index:1;padding:26px 34px 64px;max-width:1520px;width:100%;min-width:0}
h1{font-size:34px;font-weight:700;margin:0 0 22px;letter-spacing:-.02em;direction:ltr;unicode-bidi:isolate;text-align:left}
h2{font-size:22px;font-weight:700;margin:0 0 14px;letter-spacing:-.01em;direction:ltr;text-align:left}
.sec{margin-bottom:34px}
.sec-head{display:flex;align-items:center;justify-content:space-between;margin-bottom:14px}
.sec-head h2{margin:0}
.link{color:var(--accent);font-size:14px;font-weight:500}
.hrow{display:flex;flex-wrap:wrap;gap:18px}
.hcard-wrap{display:flex;align-items:center;gap:4px;width:380px;max-width:100%;padding:5px 7px 5px 5px;border-radius:var(--r);transition:background .15s}
.hcard-wrap:hover{background:rgba(255,255,255,.068)}
.hcard{display:flex;align-items:center;gap:14px;flex:1;min-width:0;padding:2px;text-align:left}
.hthumb{width:88px;height:126px;border-radius:9px;object-fit:cover;background:#1c1c1e;flex-shrink:0}
.hmeta{min-width:0;flex:1;display:flex;flex-direction:column;gap:4px}
.htitle{font-size:16px;font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;direction:ltr;unicode-bidi:isolate;text-align:left}
.hsub{font-size:13px;color:var(--muted);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;direction:ltr;unicode-bidi:isolate;text-align:left}
.haccent{font-size:13px;font-weight:500;color:var(--accent);text-align:left}
.hdone{font-size:13px;font-weight:600;color:var(--green)}
.nbadge{display:inline-block;align-self:flex-start;background:var(--accent);color:#fff;font-size:10px;font-weight:700;padding:2px 7px;border-radius:5px}
.bar{height:3.5px;border-radius:2px;background:rgba(255,255,255,.14);overflow:hidden;margin-top:2px}
.bar>i{display:block;height:100%;background:var(--accent);border-radius:2px}
.pgrid{display:grid;grid-template-columns:repeat(auto-fill,minmax(215px,1fr));gap:24px}
.pcard{display:flex;flex-direction:column;gap:6px;text-align:left;padding:6px;border-radius:var(--r);transition:background .15s;position:relative}
.pcard:hover{background:rgba(255,255,255,.068)}
.pcard.selected{background:rgba(10,132,255,.22);outline:1.5px solid var(--accent)}
.pcover-wrap{position:relative;aspect-ratio:1/1.4;border-radius:11px;overflow:hidden;background:#1c1c1e}
.pcover{width:100%;height:100%;object-fit:cover;display:block}
.pcover.dim{opacity:.32;filter:saturate(.22)}
.chk{position:absolute;right:9px;bottom:9px;width:30px;height:30px;border-radius:50%;background:var(--green);color:#fff;font-weight:800;font-size:16px;display:flex;align-items:center;justify-content:center;border:2px solid #0e0e10;box-shadow:0 2px 10px rgba(0,0,0,.55)}
.seldot{position:absolute;left:8px;bottom:8px;width:24px;height:24px;border-radius:50%;border:1.5px solid rgba(255,255,255,.72);background:rgba(0,0,0,.45);display:flex;align-items:center;justify-content:center;color:#fff;font-size:12px;font-weight:700}
.seldot.on{background:var(--accent);border-color:#fff}
.cbadge{position:absolute;left:8px;top:8px;background:var(--accent);color:#fff;font-size:10px;font-weight:700;padding:2px 6px;border-radius:5px}
.star{position:absolute;right:8px;top:8px;background:rgba(0,0,0,.68);color:#ffd60a;width:24px;height:24px;border-radius:50%;display:flex;align-items:center;justify-content:center;font-size:12px}
.pbar{position:absolute;left:8px;right:8px;bottom:8px;height:3.5px;border-radius:2px;background:rgba(0,0,0,.55);overflow:hidden}
.pbar>i{display:block;height:100%;background:var(--accent)}
.ptitle{font-size:16px;font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;direction:ltr;unicode-bidi:isolate;text-align:left}
.pmeta{font-size:13px;color:var(--muted);display:flex;align-items:center;justify-content:space-between;gap:6px;min-height:26px;direction:ltr;unicode-bidi:isolate}
.pmeta-done{color:var(--green);font-weight:600}
.more{width:32px;height:28px;border-radius:8px;display:flex;align-items:center;justify-content:center;color:var(--muted);font-size:18px;font-weight:700;flex-shrink:0}
.more:hover{background:var(--hover);color:var(--text)}
.search-in{width:100%;max-width:480px;background:#1c1c1e;color:var(--text);border:0;border-radius:10px;padding:12px 15px;font-size:15px;outline:none;margin-bottom:20px}
.head-bar{display:flex;align-items:center;gap:10px;flex-wrap:wrap;margin-bottom:12px}
.head-bar h1{margin:0;flex:1;min-width:160px}
.sub-bar{display:flex;align-items:center;gap:8px;flex-wrap:wrap;margin-bottom:18px}
.sub-bar .stats{margin-left:auto;font-size:13px;color:var(--muted)}
.pill{background:#1c1c1e;padding:9px 14px;border-radius:9px;font-size:13px;font-weight:500;color:var(--text);white-space:nowrap}
.pill.sm{padding:6px 12px;font-size:12px}
.pill:hover{background:var(--hover)}
.pill.acc{color:var(--accent)}
.pill.on{background:var(--sel);color:var(--text)}
.pill.on.acc{color:var(--accent)}
.back{width:36px;height:36px;border-radius:9px;display:flex;align-items:center;justify-content:center;font-size:20px;background:#1c1c1e;flex-shrink:0}
.back:hover{background:var(--hover)}
.hist-row{display:flex;align-items:center;gap:14px;padding:8px;border-radius:var(--r);width:100%;text-align:left}
.hist-row:hover{background:rgba(255,255,255,.065)}
.hist-thumb{width:60px;height:86px;border-radius:8px;object-fit:cover;background:#1c1c1e;flex-shrink:0}
.tag-del{font-size:11px;color:var(--orange);background:rgba(255,159,10,.16);padding:3px 8px;border-radius:6px;font-weight:600;flex-shrink:0}
.empty{background:#1c1c1e;border-radius:var(--r);padding:44px 24px;text-align:center;color:var(--muted);font-size:15px}
.empty .pill{margin-top:14px}
/* Modal / Action Sheet */
.backdrop{position:fixed;inset:0;background:rgba(0,0,0,.72);z-index:160;display:flex;align-items:center;justify-content:center;padding:16px}
.sheet{background:#1e1e22;border-radius:16px;width:100%;max-width:400px;padding:16px;display:flex;flex-direction:column;gap:8px;box-shadow:0 16px 48px rgba(0,0,0,.75);max-height:90dvh;overflow-y:auto}
.sheet-title{font-size:16px;font-weight:700;padding:4px 8px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;direction:ltr;unicode-bidi:isolate;text-align:left}
.sheet-sub{font-size:12px;color:var(--muted);padding:0 8px 6px;text-align:left}
.sheet-btn{width:100%;text-align:left;padding:12px 14px;border-radius:10px;background:#2c2c30;font-size:14px;font-weight:500;display:flex;align-items:center;justify-content:space-between;gap:8px}
.sheet-btn:hover{background:#3a3a40}
.sheet-btn.danger{color:#ff6961}
.sheet-btn.acc{color:var(--accent)}
.help-row{display:flex;gap:12px;align-items:flex-start;padding:9px 11px;border-radius:10px;background:#27272b;font-size:13px}
.help-ico{font-size:17px;width:24px;text-align:center;flex-shrink:0}
.help-lbl{font-weight:700;color:#fff;margin-bottom:2px}
.help-desc{color:var(--muted);font-size:12px;line-height:1.4}
/* Toast */
.av-toast{position:fixed;left:50%;bottom:calc(env(safe-area-inset-bottom,0px) + 112px);transform:translateX(-50%);background:rgba(28,28,32,.95);color:#fff;padding:9px 18px;border-radius:20px;font-size:13px;font-weight:600;z-index:200;pointer-events:none;box-shadow:0 8px 24px rgba(0,0,0,.6);opacity:1;transition:opacity .26s ease}
.av-toast.fade{opacity:0}
/* Clipped Workspace Slide Animations (never overlap sidebar!) */
@keyframes avSlideUp{from{opacity:.55;transform:translate3d(0,32px,0)}to{opacity:1;transform:translate3d(0,0,0)}}
@keyframes avSlideDown{from{opacity:.55;transform:translate3d(0,-32px,0)}to{opacity:1;transform:translate3d(0,0,0)}}
@keyframes avSlideLeft{from{opacity:.55;transform:translate3d(-38px,0,0)}to{opacity:1;transform:translate3d(0,0,0)}}
@keyframes avSlideRight{from{opacity:.55;transform:translate3d(38px,0,0)}to{opacity:1;transform:translate3d(0,0,0)}}
.anim-up{animation:avSlideUp .22s cubic-bezier(.22,1,.36,1)}
.anim-down{animation:avSlideDown .22s cubic-bezier(.22,1,.36,1)}
.anim-left{animation:avSlideLeft .22s cubic-bezier(.22,1,.36,1)}
.anim-right{animation:avSlideRight .22s cubic-bezier(.22,1,.36,1)}
/* Reader HUD — top/bottom slide with LIVE backdrop blur from frame 1 (no opacity/transform layer suppression) */
.rhud-top,.rhud-bot{position:fixed;left:0;right:0;z-index:95;display:flex;align-items:center;justify-content:space-between;gap:8px;pointer-events:auto}
.rhud-top{top:var(--vv-top,0px);transition:top .22s cubic-bezier(.22,1,.36,1);padding:calc(env(safe-area-inset-top,0px) + 10px) max(14px,env(safe-area-inset-left,0px),env(safe-area-inset-right,0px)) 28px;background:linear-gradient(to bottom,rgba(0,0,0,.86),rgba(0,0,0,.46) 58%,rgba(0,0,0,0))}
.rhud-top-row{position:relative;display:flex;align-items:center;justify-content:space-between;gap:8px;width:100%;min-height:36px}
.rhud-bot{bottom:var(--vv-bot,0px);transition:bottom .22s cubic-bezier(.22,1,.36,1);flex-direction:column;gap:8px;padding:24px max(14px,env(safe-area-inset-left,0px),env(safe-area-inset-right,0px)) calc(env(safe-area-inset-bottom,0px) + 12px);background:linear-gradient(to top,rgba(0,0,0,.88),rgba(0,0,0,.52) 60%,rgba(0,0,0,0))}
.rhud-bot-row{position:relative;display:flex;align-items:center;justify-content:space-between;gap:8px;width:100%;min-height:36px;flex-wrap:nowrap}
.rhud-top.hide{top:calc(var(--vv-top,0px) - 130px);pointer-events:none}
.rhud-bot.hide{bottom:calc(var(--vv-bot,0px) - 170px);pointer-events:none}
.rhud-title,.rhud-page-lbl{position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);text-align:center;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;direction:ltr;unicode-bidi:isolate;pointer-events:none;line-height:1.2;margin:0}
.rhud-title{font-weight:600;font-size:14px;max-width:calc(100% - 260px)}
.rhud-page-lbl{font-size:13px;font-weight:700;color:rgba(255,255,255,.94);max-width:calc(100% - 220px)}
.rhud-btns{display:flex;align-items:center;gap:6px;flex:0 0 auto;position:relative;z-index:2}
.rhud-top-row>.rbtn,.rhud-bot-row>.rbtn{position:relative;z-index:2}
.pin-head{display:flex;align-items:center;justify-content:space-between;padding:4px 8px;font-size:12px;font-weight:700;color:var(--muted);text-transform:uppercase;letter-spacing:.05em;width:100%}
.pin-head:hover{color:var(--text)}
.pin-row{display:flex;align-items:center;gap:2px;width:100%}
.pin-row .nav{flex:1;min-width:0;padding:8px 11px;font-size:14px}
.pin-row .nav span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.pin-unpin{width:26px;height:26px;border-radius:7px;display:flex;align-items:center;justify-content:center;color:var(--muted);font-size:14px;flex-shrink:0}
.pin-unpin:hover{background:var(--hover);color:var(--text)}
.rsync-banner{position:fixed;left:50%;transform:translateX(-50%);top:calc(var(--vv-top,0px) + env(safe-area-inset-top,0px) + 58px);z-index:105;display:flex;align-items:center;gap:8px;flex-wrap:wrap;justify-content:center;max-width:min(92vw,540px);padding:9px 12px;border-radius:14px;background:rgba(24,24,28,.92);border:1px solid rgba(255,255,255,.16);-webkit-backdrop-filter:blur(14px);backdrop-filter:blur(14px);box-shadow:0 10px 28px rgba(0,0,0,.6);font-size:12px;color:#fff}
.rsync-msg{font-weight:600;line-height:1.3;direction:ltr;unicode-bidi:isolate}
.rsync-act{background:var(--accent);color:#fff;padding:5px 10px;border-radius:8px;font-size:12px;font-weight:700;white-space:nowrap}
.rsync-act:hover{filter:brightness(1.1)}
.rsync-dim{background:rgba(255,255,255,.14);color:#fff;padding:5px 10px;border-radius:8px;font-size:12px;font-weight:600;white-space:nowrap}
.rsync-dim:hover{background:rgba(255,255,255,.22)}
.rscrub{width:100%;height:6px;accent-color:var(--accent);cursor:pointer;margin:0}
.rscrub.rtl{direction:rtl}
.rbtn{background:rgba(255,255,255,.16);color:#fff;padding:7px 11px;border-radius:9px;font-size:12px;font-weight:600;-webkit-backdrop-filter:blur(12px);backdrop-filter:blur(12px);white-space:nowrap;flex-shrink:0}
.rbtn:hover{background:rgba(255,255,255,.24)}
.rbtn:disabled{opacity:.35}
.rbtn.act{background:rgba(10,132,255,.65)}
/* Scroll Mode: ZERO squish, aspect-ratio preserved, two-phase GPU pinch! */
.rscroll-vp{position:fixed;inset:0;height:100dvh;overflow-y:auto;overflow-x:hidden;-webkit-overflow-scrolling:touch;overscroll-behavior:contain;background:#000;z-index:60;touch-action:pan-y pan-x}
.rscroll-vp.endless{scrollbar-width:none;-ms-overflow-style:none}
.rscroll-vp.endless::-webkit-scrollbar{display:none;width:0;height:0}
.endless-ch{width:100%;display:block}
.endless-div{display:flex;align-items:center;gap:12px;width:100%;padding:8px 0;margin:0;color:rgba(255,255,255,.88);font-size:12px;font-weight:700;letter-spacing:.04em;user-select:none}
.endless-div::before,.endless-div::after{content:"";flex:1;height:1px;background:rgba(255,255,255,.55)}
.filter-row{display:flex;align-items:center;gap:10px;flex-wrap:wrap;margin-bottom:18px}
.filter-in,.filter-sel{background:#1c1c1e;color:var(--text);border:0;border-radius:10px;padding:10px 13px;font-size:14px;outline:none}
.filter-sel{cursor:pointer;min-width:140px}
.filter-in.sm{max-width:130px;padding:9px 11px;font-size:13px}
.filter-in.ch{max-width:210px;padding:7px 11px;font-size:12px;border-radius:8px}
.pager{display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap;margin-top:20px;padding-top:12px}
.pager-btns{display:flex;align-items:center;gap:6px;flex-wrap:wrap}
.pager-btn{min-width:34px;height:34px;padding:0 10px;border-radius:9px;background:#1c1c1e;font-size:13px;font-weight:600;color:var(--text)}
.pager-btn:hover{background:var(--hover)}
.pager-btn.on{background:var(--accent);color:#fff}
.pager-btn:disabled{opacity:.35;cursor:default}
.hist-row.selected{background:rgba(10,132,255,.2);outline:1.5px solid var(--accent)}
.hist-check{width:22px;height:22px;border-radius:50%;border:1.5px solid rgba(255,255,255,.55);background:rgba(0,0,0,.35);display:flex;align-items:center;justify-content:center;font-size:12px;font-weight:700;color:#fff;flex-shrink:0}
.hist-check.on{background:var(--accent);border-color:#fff}
.sub-tabs{display:flex;gap:8px;margin-bottom:18px;flex-wrap:wrap}
.rset-toggle{display:flex;align-items:center;justify-content:space-between;padding:12px 14px;border-radius:10px;background:#27272b;font-size:14px;font-weight:600}
.sw{padding:5px 12px;border-radius:999px;font-size:12px;font-weight:700;background:#3a3a40;color:var(--muted)}
.sw.on{background:var(--accent);color:#fff}
.rscroll-doc{width:960px;max-width:none;min-height:100%;background:#000;padding:0;margin:0 auto;transform-origin:0 0}
.rscroll-doc img{display:block;width:100%;height:auto;margin:0;background:#09090a;user-select:none;-webkit-user-drag:none}
.rscroll-doc img.rscroll-img-pending{min-height:460px}
/* End-of-Chapter Footer */
.eoc{max-width:680px;margin:0 auto;padding:44px 20px 120px;text-align:center;display:flex;flex-direction:column;align-items:center;gap:14px}
.eoc-title{font-size:13px;color:var(--muted);text-transform:uppercase;letter-spacing:.08em}
.eoc-ch{font-size:20px;font-weight:700;direction:ltr;unicode-bidi:isolate}
.eoc-btns{display:flex;gap:12px;flex-wrap:wrap;justify-content:center;width:100%;margin-top:6px}
.eoc-btn{padding:13px 24px;border-radius:12px;font-size:15px;font-weight:600;background:#1c1c1e;color:#fff;min-width:168px}
.eoc-btn:hover{background:#2c2c2e}
.eoc-btn.primary{background:var(--accent);color:#fff}
.eoc-btn:disabled{opacity:.35}
.rpaged-eoc{position:fixed;left:50%;transform:translateX(-50%);bottom:calc(env(safe-area-inset-bottom,0px) + 92px);z-index:96;display:flex;gap:10px;padding:8px 10px;border-radius:14px;background:rgba(24,24,27,.94);backdrop-filter:blur(12px)}
/* Paged Mode: 3-slot GPU sliding track ported from manga-viewer.js */
.rpaged-root{position:fixed;inset:0;height:100dvh;background:#000;z-index:60;overflow:hidden;touch-action:none;user-select:none;-webkit-user-select:none}
.rpaged-track{display:flex;width:300%;height:100%;transform:translate3d(-33.3333%,0,0);transition:transform .26s cubic-bezier(.25,.46,.45,.94);will-change:transform}
.rpaged-track.no-trans{transition:none}
.rpaged-slot{flex:0 0 33.3333%;width:33.3333%;height:100%;overflow:hidden;display:flex;align-items:center;justify-content:center;position:relative}
.rpaged-zoom{width:100%;height:100%;display:flex;align-items:center;justify-content:center;gap:0;transform-origin:center center;transform:translate3d(0,0,0) scale(1);transition:transform .24s cubic-bezier(.25,.46,.45,.94);will-change:transform}
.rpaged-zoom.no-trans{transition:none!important}
.rpaged-zoom.spread.rtl{flex-direction:row-reverse}
.rpaged-zoom img{max-width:100%;max-height:100%;width:auto;height:auto;object-fit:contain;display:block;pointer-events:none;-webkit-user-drag:none}
.rpaged-zoom.spread img{max-width:50%;max-height:100%;height:100%;width:auto}
.rpaged-zoom.spread .blank-half{height:100%;flex:0 0 50%;max-width:50%}
@media(max-width:760px){
  .app{flex-direction:column}
  .side{width:100%;height:auto;position:sticky;top:0;left:0;bottom:auto;overflow-y:visible;z-index:25;flex-direction:row;align-items:center;padding:10px 12px;background:rgba(24,24,27,.96);-webkit-backdrop-filter:blur(12px);backdrop-filter:blur(12px);border-right:0;border-bottom:1px solid #2c2c30;gap:10px;flex-wrap:wrap}
  .main-wrap{margin-left:0}
  .home-bg-layer{left:0}
  .brand{font-size:18px;padding:0 4px}
  .sec-switch{padding:2px}
  .sec-switch button{padding:5px 8px;font-size:12px}
  .group{flex-direction:row;overflow-x:auto;flex:1;padding:3px}
  .nav{padding:7px 11px;font-size:13px;white-space:nowrap;width:auto}
  .main{padding:18px 14px 48px}
  h1{font-size:26px}
  .hcard-wrap{width:100%}
  .pgrid{grid-template-columns:repeat(auto-fill,minmax(144px,1fr));gap:14px}
  .rbtn{padding:6px 9px;font-size:11px}
  .rhud-title{max-width:calc(100% - 196px)}
  .rhud-page-lbl{max-width:calc(100% - 168px)}
  #pinned-wrap{width:100%;order:3}
  #pinned-wrap .group{flex-direction:row;overflow-x:auto;gap:4px}
  #pinned-wrap .pin-row{width:auto;flex-shrink:0}
  #pinned-wrap .pin-head{display:none}
  #pinned-wrap .pin-unpin{display:none}
}
</style>
</head>
<body>
<div class="app" id="app-shell">
  <aside class="side">
    <div class="brand" id="brand-lbl">Manga</div>
    <div class="sec-switch" id="sec-switch" style="display:none">
      <button class="active" data-sec="manga" onclick="setSection('manga')">Manga</button>
      <button data-sec="novels" onclick="setSection('novels')">Novels</button>
    </div>
    <nav class="group">
      <button class="nav active" data-tab="home" onclick="go('home')"><span>Reading Now</span></button>
      <button class="nav" data-tab="favorites" onclick="go('favorites')"><span>Favorites</span></button>
      <button class="nav" data-tab="all" onclick="go('all')" id="nav-all"><span>All Manga</span></button>
      <button class="nav" data-tab="search" onclick="go('search')"><span>Search</span></button>
      <button class="nav" data-tab="history" onclick="go('history')"><span>History</span></button>
    </nav>
    <div id="pinned-wrap" style="display:none"></div>
    <div class="group" style="margin-top:auto">
      <button class="nav" data-tab="archive" onclick="go('archive')"><span>Archive</span><span class="nav-cnt" id="arch-cnt">0</span></button>
    </div>
  </aside>
  <div class="main-wrap">
    <div class="home-bg-layer" id="home-bg-layer"><div class="home-bg-dim" id="home-bg-dim"></div></div>
    <main class="main" id="view"><div class="empty">Loading library…</div></main>
  </div>
</div>
<div id="reader-root"></div>
<div id="modal-root"></div>
<script>
const S={
  sec:localStorage.getItem('av_sec')||'manga',
  tab:'home', home:null, series:null, q:'', chQ:'',
  hq:'', hWork:'', hVol:'', hNum:'', hPage:1, hData:null, hSelMode:false, hSelKeys:new Set(),
  archSub:'series', mumList:[],
  gridFilter:'all',
  reader:null,
  readerAC:null,
  mode:localStorage.getItem('av_mode')||'scroll',
  endless:localStorage.getItem('av_endless')==='1',
  endlessChs:[], endlessLoading:false, endlessGlobalImgs:[], endlessActiveChIdx:0,
  dir:localStorage.getItem('av_dir')||'rtl',
  spreadPref:localStorage.getItem('av_spread')||'single',
  fitMode:localStorage.getItem('av_fit')||'fit',
  hFit:false,
  scrollZoom:1,
  isZooming:false,
  hud:true, navSeq:0, selMode:false, selKeys:new Set(),
  savedScrollY:0,
  pz:{scale:1,tx:0,ty:0},
  slots:[], slotIdx:0, readingPage:0,
  momentumId:0, bounceId:0,
  lastTouchTs:0,
  pendingAnim:'',
  syncVer:0,
  io:null,
  preloadImgs:new Map(),
  toastTimer:0,
  isPseudoFs:false,
  pinOpen:localStorage.getItem('av_pin_open')!=='0'
};
const TAB_ORDER={home:0,favorites:1,all:2,search:3,history:4,archive:5};
const CLIENT_SESSION_ID=Math.random().toString(16).slice(2,10)+Date.now().toString(36).slice(-4);
const $=id=>document.getElementById(id);
const esc=s=>String(s??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const fmtSz=b=>!b?'':b>=1073741824?(b/1073741824).toFixed(2)+' GB':b>=1048576?(b/1048576).toFixed(1)+' MB':Math.round(b/1024)+' KB';

function detectClientDevice(){
  const ua=navigator.userAgent||'';
  if(/iPad/i.test(ua) || (/Macintosh/i.test(ua) && navigator.maxTouchPoints>1)) return 'iPad';
  if(/iPhone|iPod/i.test(ua)) return 'iPhone';
  if(/Android/i.test(ua)) return 'Android';
  if(/Windows/i.test(ua)) return 'Windows';
  if(/Macintosh/i.test(ua)) return 'Mac';
  if(/Linux/i.test(ua)) return 'Linux';
  return 'Web';
}
const CLIENT_DEVICE=detectClientDevice();

function showToast(msg){
  const old=document.querySelector('.av-toast');
  if(old) old.remove();
  clearTimeout(S.toastTimer);
  const el=document.createElement('div');
  el.className='av-toast';
  el.textContent=msg;
  document.body.appendChild(el);
  S.toastTimer=setTimeout(()=>{
    el.classList.add('fade');
    setTimeout(()=>el.remove(),280);
  },1600);
}

function applyAccent(hex){if(hex)document.documentElement.style.setProperty('--accent',hex);}
function applyHomeBg(){
  const layer=$('home-bg-layer'), dim=$('home-bg-dim');
  if(!layer||!dim) return;
  const bg=S.home&&S.home.home_bg;
  const show=!S.reader && S.tab!=='series' && bg && bg.enabled;
  if(show){
    const nextUrl=`url('/api/home-bg?v=${bg.v||0}')`;
    if(layer.dataset.bgUrl!==nextUrl){
      layer.dataset.bgUrl=nextUrl;
      layer.style.backgroundImage=nextUrl;
    }
    layer.style.display='block';
    layer.style.backgroundSize=bg.fit||'cover';
    dim.style.background=`rgba(0,0,0,${bg.dim??0.55})`;
  } else {
    layer.style.display='none';
  }
}
function morphNodeChildren(parent,nextParent){
  const curList=[...parent.childNodes];
  const nextList=[...nextParent.childNodes];
  const max=Math.max(curList.length,nextList.length);
  for(let i=0;i<max;i++){
    const a=curList[i], b=nextList[i];
    if(!b){if(a)parent.removeChild(a);continue;}
    if(!a){parent.appendChild(b.cloneNode(true));continue;}
    if(a.nodeType!==b.nodeType||a.nodeName!==b.nodeName){
      parent.replaceChild(b.cloneNode(true),a);
      continue;
    }
    if(a.nodeType===3){
      if(a.nodeValue!==b.nodeValue) a.nodeValue=b.nodeValue;
      continue;
    }
    if(a.nodeType===1){
      // Sync attributes in-place, never re-assigning identical img.src (prevents flicker!)
      const aAttrs=[...a.attributes];
      for(const at of aAttrs){
        if(!b.hasAttribute(at.name)) a.removeAttribute(at.name);
      }
      for(const at of [...b.attributes]){
        if(a.tagName==='IMG'&&at.name==='src'&&a.getAttribute('src')===at.value) continue;
        if(a.getAttribute(at.name)!==at.value) a.setAttribute(at.name,at.value);
      }
      if(a.tagName!=='IMG'&&a.tagName!=='INPUT'&&a.tagName!=='TEXTAREA'&&a.tagName!=='SELECT'){
        morphNodeChildren(a,b);
      } else if(a.tagName==='SELECT'){
        morphNodeChildren(a,b);
      }
    }
  }
}
function morphHtml(root,html){
  if(!root) return;
  if(root._lastHtml===html) return;
  const tpl=document.createElement('template');
  tpl.innerHTML=html;
  morphNodeChildren(root,tpl.content);
  root._lastHtml=html;
}
function setActiveNav(tab){document.querySelectorAll('.nav').forEach(b=>b.classList.toggle('active',b.dataset.tab===tab));}
function triggerViewAnim(dir){S.pendingAnim=dir||'';}
function applyViewAnim(){
  const v=$('view'); if(!v||!S.pendingAnim) return;
  const cls='anim-'+S.pendingAnim; S.pendingAnim='';
  v.classList.remove('anim-up','anim-down','anim-left','anim-right');
  void v.offsetWidth;
  v.classList.add(cls);
}
function sectionSeries(listOverride){
  const all=listOverride||((S.home&&S.home.series)||[]);
  const archCount=((S.home&&S.home.archived)||[]).length + ((S.home&&S.home.mummified_count)||0);
  const ac=$('arch-cnt'); if(ac) ac.textContent=archCount;
  const hasNovels=((S.home&&S.home.series)||[]).concat((S.home&&S.home.archived)||[]).some(s=>s.section==='novels');
  const sw=$('sec-switch');
  if(sw) sw.style.display=hasNovels?'flex':'none';
  if(!hasNovels) return all;
  return all.filter(s=>(s.section||'manga')===S.sec);
}
function setSection(sec){
  if(S.sec===sec) return;
  const dir=sec==='novels'?'right':'left';
  S.sec=sec;
  localStorage.setItem('av_sec',sec);
  document.querySelectorAll('#sec-switch button').forEach(b=>b.classList.toggle('active',b.dataset.sec===sec));
  const lbl=$('brand-lbl'); if(lbl) lbl.textContent=sec==='novels'?'Novels':'Manga';
  const navAll=$('nav-all'); if(navAll) navAll.querySelector('span').textContent=sec==='novels'?'All Novels':'All Manga';
  S.series=null; S.tab='home'; setActiveNav('home'); triggerViewAnim(dir); applyHomeBg(); render();
}
function pageUrl(sid,enc,i){return `/api/read/${esc(sid)}/${enc}/page/${i}`;}

function pushAppHistory(stateObj){
  try{history.pushState(stateObj,'','#'+(stateObj.type||'home'));}catch(_){}
}
window.addEventListener('popstate',e=>{
  const st=e.state;
  if(S.reader){closeReader(true);return;}
  if(!st||st.type==='tab'){go((st&&st.tab)||'home',true);}
  else if(st.type==='series'&&st.id){openSeries(st.id,'left',true);}
});

async function go(tab,fromPop){
  const seq=++S.navSeq;
  const prevTab=S.tab;
  if(prevTab==='series') triggerViewAnim('left');
  else if(prevTab!==tab && prevTab in TAB_ORDER && tab in TAB_ORDER){
    triggerViewAnim(TAB_ORDER[tab]>TAB_ORDER[prevTab]?'up':'down');
  }
  S.tab=tab; S.series=null; S.selMode=false; S.selKeys.clear();
  setActiveNav(tab);
  applyHomeBg();
  if(!fromPop) pushAppHistory({type:'tab',tab});
  if(S.home) render();
  try{
    const r=await fetch('/api/home');
    if(seq!==S.navSeq) return;
    S.home=await r.json();
    S.syncVer=S.home.sync_version||0;
    applyAccent(S.home.accent_hex);
    applyHomeBg();
    if(tab==='history') await fetchHistory(true);
    if(tab==='archive') await fetchMummified();
    if(S.tab===tab) render();
  }catch(_){}
}
function togglePinSection(){
  S.pinOpen=!S.pinOpen;
  localStorage.setItem('av_pin_open',S.pinOpen?'1':'0');
  renderPinnedSidebar();
}
function renderPinnedSidebar(){
  const wrap=$('pinned-wrap'); if(!wrap) return;
  const list=(S.home&&S.home.pinned_series)||[];
  if(!list.length){wrap.style.display='none';wrap._lastHtml='';wrap.innerHTML='';return;}
  wrap.style.display='';
  const activeSid=(S.tab==='series'&&S.series)?S.series.id:'';
  let h=`<button class="pin-head" onclick="togglePinSection()"><span>Pinned (${list.length})</span><span>${S.pinOpen?'▾':'▸'}</span></button>`;
  if(S.pinOpen){
    h+='<div class="group">'+list.map(ps=>`<div class="pin-row">
      <button class="nav ${activeSid===ps.id?'active':''}" onclick="openSeries('${esc(ps.id)}','right')"><span>${esc(ps.name)}</span></button>
      <button class="pin-unpin" title="Unpin" onclick="event.stopPropagation();togglePin('${esc(ps.id)}')">×</button>
    </div>`).join('')+'</div>';
  }
  morphHtml(wrap,h);
}
async function togglePin(sid){
  closeModal();
  try{
    const r=await fetch('/api/pin',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:sid})});
    const d=await r.json();
    if(d&&d.ok){
      showToast(d.pinned?'Pinned to sidebar':'Unpinned from sidebar');
      await refreshHome();
      if(S.tab==='series'&&S.series) await openSeries(S.series.id,'',true,true); else render();
    }
  }catch(_){}
}
async function refreshHome(){
  try{
    const r=await fetch('/api/home');
    S.home=await r.json();
    S.syncVer=S.home.sync_version||0;
    applyAccent(S.home.accent_hex);
    applyHomeBg();
    renderPinnedSidebar();
  }catch(_){}
}
async function fetchHistory(keepPage){
  if(!keepPage) S.hPage=1;
  const qs=new URLSearchParams({
    page:String(S.hPage||1),
    per_page:'50',
    q:S.hq||'',
    work:S.hWork||'',
    vol:S.hVol||'',
    num:S.hNum||''
  });
  try{
    const r=await fetch('/api/history?'+qs.toString());
    if(r.ok) S.hData=await r.json();
  }catch(_){}
}
async function fetchMummified(){
  try{
    const r=await fetch('/api/mummified');
    if(r.ok){
      const d=await r.json();
      S.mumList=d.chapters||[];
    }
  }catch(_){}
}
async function openSeries(id,animDir,fromPop,preserveFilter){
  const seq=++S.navSeq;
  const sameSeries=S.series && S.series.id===id;
  triggerViewAnim(animDir||'right');
  S.tab='series'; S.selMode=false; S.selKeys.clear(); setActiveNav('all');
  applyHomeBg();
  if(!fromPop) pushAppHistory({type:'series',id});
  const r=await fetch('/api/series/'+encodeURIComponent(id));
  if(seq!==S.navSeq) return;
  S.series=await r.json();
  if(!preserveFilter && !sameSeries){
    S.chQ='';
    S.gridFilter=S.series.default_grid_filter || (S.home&&S.home.default_grid_filter) || 'all';
  }
  render();
  if(!preserveFilter && !sameSeries) window.scrollTo(0,0);
}
function setGridFilter(f){
  S.gridFilter=(f==='unread')?'unread':'all';
  render();
}
async function toggleBlurUnread(sid){
  try{
    const r=await fetch('/api/blur-unread',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:sid})});
    const d=await r.json();
    if(d&&d.ok&&S.series&&S.series.id===sid){
      S.series.blur_unread=!!d.blur_unread;
      showToast(d.blur_unread?'Unread posters blurred':'Unread posters unblurred');
      render();
    }
  }catch(_){}
}
function render(){
  const v=$('view');
  if(!S.home){v.innerHTML='<div class="empty">Loading…</div>';return;}
  renderPinnedSidebar();
  const secList=sectionSeries();
  const secIds=new Set(secList.map(s=>s.id));
  const isNovels=S.sec==='novels';
  if(S.tab==='home'){
    let h='<h1>Reading Now</h1>';
    const rnow=(S.home.reading_now||[]).filter(it=>secIds.has(it.series_id));
    if(rnow.length){
      h+='<div class="sec"><h2>Pick Up Where You Left Off</h2><div class="hrow">';
      for(const it of rnow){
        const pct=it.total_pages?Math.round(((it.page+1)/it.total_pages)*100):0;
        h+=`<div class="hcard-wrap">
          <button class="hcard" onclick="openReader('${esc(it.series_id)}','${esc(it.chapter_key)}')">
            <img class="hthumb" loading="lazy" src="/api/chapter-cover/${esc(it.series_id)}/${encodeURIComponent(it.chapter_key)}">
            <div class="hmeta"><div class="htitle">${esc(it.chapter_title)}</div><div class="hsub">${esc(it.series_name)}</div>
            <div class="hsub">${esc(it.when)}</div><div class="haccent">${pct}% · P.${it.page+1}${it.total_pages?'/'+it.total_pages:''}</div>
            <div class="bar"><i style="width:${pct}%"></i></div></div>
          </button>
          <button class="more" onclick="event.stopPropagation();openChapterMenu('${esc(it.series_id)}','${esc(it.chapter_key)}','${esc(it.chapter_title)}',0,0,1)">⋯</button>
        </div>`;
      }
      h+='</div></div>';
    }
    const nup=(S.home.next_up||[]).filter(it=>secIds.has(it.series_id));
    if(nup.length){
      h+='<div class="sec"><h2>Next Up</h2><div class="hrow">';
      for(const it of nup){
        h+=`<div class="hcard-wrap">
          <button class="hcard" onclick="openReader('${esc(it.series_id)}','${esc(it.chapter_key)}')">
            <img class="hthumb" loading="lazy" src="/api/chapter-cover/${esc(it.series_id)}/${encodeURIComponent(it.chapter_key)}">
            <div class="hmeta"><div class="htitle">${esc(it.chapter_title)}</div><div class="hsub">${esc(it.series_name)}</div>
            <div class="hsub">After ${esc(it.last_finished_title)}</div><div class="haccent">${isNovels?'Next Volume':'Next Chapter'}</div></div>
          </button>
          <button class="more" onclick="event.stopPropagation();openChapterMenu('${esc(it.series_id)}','${esc(it.chapter_key)}','${esc(it.chapter_title)}',0,0,0)">⋯</button>
        </div>`;
      }
      h+='</div></div>';
    }
    const nch=(S.home.new_chapters||[]).filter(nb=>secIds.has(nb.series_id));
    const pinnedById=new Set(((S.home&&S.home.pinned_series)||[]).map(p=>p.id));
    if(nch.length){
      h+=`<div class="sec"><div class="sec-head"><h2>${isNovels?'New Books':'New Chapters'}</h2><span class="link">Last 7 days</span></div><div class="hrow">`;
      for(const nb of nch){
        h+=`<div class="hcard-wrap">
          <button class="hcard" onclick="openSeries('${esc(nb.series_id)}')">
            <img class="hthumb" loading="lazy" src="/api/chapter-cover/${esc(nb.series_id)}/${encodeURIComponent(nb.latest_key)}">
            <div class="hmeta"><span class="nbadge">${esc(nb.badge)}</span><div class="htitle">${esc(nb.headline)}</div>
            <div class="hsub">${esc(nb.series_name)}</div><div class="hsub">${esc(nb.when)}</div></div>
          </button>
          <button class="more" onclick="event.stopPropagation();openSeriesMenu('${esc(nb.series_id)}','${esc(nb.series_name)}',0,0,${pinnedById.has(nb.series_id)?1:0})">⋯</button>
        </div>`;
      }
      h+='</div></div>';
    }
    h+=`<div class="sec"><div class="sec-head"><h2>${isNovels?'Your Novels':'Your Manga'}</h2><button class="link" onclick="go('all')">See All</button></div>`;
    h+=renderSeriesGrid(secList,false);
    h+='</div>';
    if(v._renderedKey==='home') morphHtml(v,h); else {v._renderedKey='home';v._lastHtml=h;v.innerHTML=h;}
  } else if(S.tab==='favorites'){
    const favS=secList.filter(s=>s.is_favorite);
    const favC=(S.home.favorite_chapters||[]);
    let h='<h1>Favorites</h1>';
    if(!favS.length && !favC.length){h+='<div class="empty">No favorites yet. Tap ⋯ on any item to add it.</div>';}
    if(favS.length){h+=`<div class="sec"><h2>Series</h2>${renderSeriesGrid(favS,false)}</div>`;}
    if(favC.length){
      h+='<div class="sec"><h2>Chapters</h2>';
      for(const ch of favC){
        h+=`<div class="hist-row">
          <button style="display:flex;align-items:center;gap:14px;flex:1;min-width:0;text-align:left" onclick="openReader('${esc(ch.series_id)}','${esc(ch.chapter_key)}')">
            <img class="hist-thumb" loading="lazy" src="/api/chapter-cover/${esc(ch.series_id)}/${encodeURIComponent(ch.chapter_key)}">
            <div class="hmeta"><div class="htitle">${esc(ch.title)}</div><div class="hsub">${esc(ch.series_name)} · ${esc(ch.chapter_badge)}</div></div>
          </button>
          <button class="more" onclick="openChapterMenu('${esc(ch.series_id)}','${esc(ch.chapter_key)}','${esc(ch.title)}',${ch.completed?1:0},1)">⋯</button>
        </div>`;
      }
      h+='</div>';
    }
    if(v._renderedKey==='favorites') morphHtml(v,h); else {v._renderedKey='favorites';v._lastHtml=h;v.innerHTML=h;}
  } else if(S.tab==='all'){
    const h=`<h1>${isNovels?'All Novels':'All Manga'}</h1>${renderSeriesGrid(secList,false)}`;
    if(v._renderedKey==='all') morphHtml(v,h); else {v._renderedKey='all';v._lastHtml=h;v.innerHTML=h;}
  } else if(S.tab==='archive'){
    const archList=sectionSeries(S.home.archived||[]);
    const mumCnt=(S.mumList&&S.mumList.length)||S.home.mummified_count||0;
    let h=`<h1>Archive</h1>
    <div class="sub-tabs">
      <button class="pill ${S.archSub==='series'?'on acc':''}" onclick="setArchSub('series')">Archived Series (${archList.length})</button>
      <button class="pill ${S.archSub==='mummified'?'on acc':''}" onclick="setArchSub('mummified')">Mummified (${mumCnt})</button>
    </div>`;
    if(S.archSub==='series'){
      h+=archList.length?renderSeriesGrid(archList,true):'<div class="empty">Archive is empty. Tap ⋯ → Archive Series on any work.</div>';
    } else {
      if(!S.mumList||!S.mumList.length){
        h+='<div class="empty">No mummified chapters yet. Open any chapter and tap ⚙ → Mummify Chapter.</div>';
      } else {
        h+='<div class="pgrid">'+S.mumList.map(ch=>`<div class="pcard">
          <button style="text-align:left;width:100%" onclick="openMummifiedReader('${esc(ch.id)}')">
            <div class="pcover-wrap"><img class="pcover" loading="lazy" src="/api/mummified/${esc(ch.id)}/cover"></div>
            <div class="ptitle" style="margin-top:8px">${esc(ch.chapter_title)}</div>
          </button>
          <div class="pmeta"><span>${esc(ch.series_name)} · ${esc(fmtSz(ch.size_bytes))}</span><button class="more" onclick="openMumMenu('${esc(ch.id)}','${esc(ch.chapter_title)}')">⋯</button></div>
        </div>`).join('')+'</div>';
      }
    }
    const ak='archive:'+S.archSub;
    if(v._renderedKey===ak) morphHtml(v,h); else {v._renderedKey=ak;v._lastHtml=h;v.innerHTML=h;}
  } else if(S.tab==='search'){
    const ql=S.q.trim().toLowerCase();
    const list=secList.filter(s=>!ql||s.name.toLowerCase().includes(ql));
    v._renderedKey='search';
    v._lastHtml='';
    v.innerHTML=`<h1>Search</h1><input id="sin" class="search-in" placeholder="Search…" value="${esc(S.q)}" oninput="S.q=this.value;renderSearchResults()"><div id="sres">${renderSeriesGrid(list,false)}</div>`;
    const inp=$('sin'); if(inp){inp.focus();inp.setSelectionRange(inp.value.length,inp.value.length);}
  } else if(S.tab==='history'){
    v._renderedKey='history';
    v._lastHtml='';
    v.innerHTML=buildHistoryViewHtml();
  } else if(S.tab==='series' && S.series){
    const s=S.series;
    const allCh=s.chapters||[];
    const unreadChCount=allCh.filter(c=>!c.completed).length;
    const chQl=S.chQ.trim().toLowerCase();
    const shownCh=allCh.filter(c=>{
      if(S.gridFilter==='unread' && c.completed) return false;
      if(chQl && !(c.title.toLowerCase().includes(chQl) || (c.chapter_badge||'').toLowerCase().includes(chQl))) return false;
      return true;
    });
    const blurUnread=!!s.blur_unread;
    const backAction=s.parent_id?`openSeries('${esc(s.parent_id)}','left')`:`go('home')`;
    let h=`<div class="head-bar"><button class="back" onclick="${backAction}">‹</button><h1>${esc(s.name)}</h1>`;
    if(S.selMode){
      h+=`<button class="pill" onclick="selAll()">All</button>
          <button class="pill acc" onclick="bulkMark(true)">Read (${S.selKeys.size})</button>
          <button class="pill" onclick="bulkMark(false)">Unread</button>
          <button class="pill on" onclick="S.selMode=false;S.selKeys.clear();render()">Done</button>`;
    } else {
      if(s.resume_key) h+=`<button class="pill acc" onclick="openReader('${esc(s.id)}','${esc(s.resume_key)}')">Resume</button>`;
      h+=`<button class="pill ${s.is_pinned?'on acc':''}" onclick="togglePin('${esc(s.id)}')">${s.is_pinned?'Pinned':'Pin'}</button>`;
      h+=`<button class="pill" onclick="S.selMode=true;S.selKeys.clear();render()">Select</button>`;
      h+=`<button class="pill ${blurUnread?'on acc':''}" onclick="toggleBlurUnread('${esc(s.id)}')">${blurUnread?'Unblur':'Blur Unread'}</button>`;
      h+=`<button class="pill" onclick="openDownloadSheet('${esc(s.id)}','${esc(s.name)}')">Download</button>`;
      h+=`<button class="pill" onclick="openSeriesMenu('${esc(s.id)}','${esc(s.name)}',${s.is_favorite?1:0},0,${s.is_pinned?1:0})">⋯</button>`;
    }
    h+=`</div>`;
    h+=`<div class="sub-bar">
      <button class="pill sm ${S.gridFilter==='all'?'on':''}" onclick="setGridFilter('all')">All</button>
      <button class="pill sm ${S.gridFilter==='unread'?'on':''}" onclick="setGridFilter('unread')">Unread ${unreadChCount}</button>
      <input class="filter-in ch" placeholder="Filter chapters…" value="${esc(S.chQ)}" oninput="S.chQ=this.value;renderSeriesChapters()">
      <span class="stats" id="series-stats">${shownCh.length} of ${allCh.length} shown · ${s.completed_count}/${s.total_chapters} read</span>
    </div>`;
    h+=`<div id="series-grid-wrap">${buildSeriesChaptersHtml(s,shownCh)}</div>`;
    const sk='series:'+s.id;
    if(v._renderedKey===sk) morphHtml(v,h); else {v._renderedKey=sk;v._lastHtml=h;v.innerHTML=h;}
  }
  applyViewAnim();
}
function buildSeriesChaptersHtml(s,shownCh){
  const blurUnread=!!s.blur_unread;
  if(!shownCh.length){
    return `<div class="empty">${S.gridFilter==='unread'?'All chapters are read!<div><button class="pill acc" onclick="setGridFilter(\'all\')">Show All Chapters</button></div>':'No chapters found.'}</div>`;
  }
  let h='<div class="pgrid">';
  for(const ch of shownCh){
    const useBlur=blurUnread && !ch.completed;
    if(ch.is_folder){
      const cov=`/api/cover/${esc(ch.sub_series_id)}${useBlur?'?blur=1':''}`;
      const sub=ch.sub_total>0?`${ch.sub_completed}/${ch.sub_total} read`:'Folder';
      h+=`<div class="pcard">
        <button style="text-align:left;width:100%" onclick="openSeries('${esc(ch.sub_series_id)}','right')">
          <div class="pcover-wrap"><img class="pcover ${ch.completed?'dim':''}" loading="lazy" src="${cov}">${ch.completed?'<div class="chk">✓</div>':(ch.progress>0?`<div class="pbar"><i style="width:${Math.round(ch.progress*100)}%"></i></div>`:'')}</div>
          <div class="ptitle" style="margin-top:8px">${esc(ch.title)}</div>
        </button>
        <div class="pmeta"><span class="${ch.completed?'pmeta-done':''}">${esc(ch.completed?'✓ '+sub:sub)}</span><button class="more" onclick="openSeries('${esc(ch.sub_series_id)}','right')">›</button></div>
      </div>`;
      continue;
    }
    const cov=`/api/chapter-cover/${esc(s.id)}/${encodeURIComponent(ch.key)}${useBlur?'?blur=1':''}`;
    const isSel=S.selKeys.has(ch.key);
    const badge=ch.completed?'<div class="chk">✓</div>':(ch.progress>0?`<div class="pbar"><i style="width:${Math.round(ch.progress*100)}%"></i></div>`:'');
    const selDot=S.selMode?`<div class="seldot ${isSel?'on':''}">${isSel?'✓':''}</div>`:'';
    const newB=(ch.is_new&&!ch.completed)?'<div class="cbadge">NEW</div>':'';
    const starB=ch.is_favorite?'<div class="star">★</div>':'';
    const rawSub=[ch.chapter_badge,fmtSz(ch.size_bytes),ch.pages?ch.pages+'p':''].filter(Boolean).join(' · ')||(ch.completed?'Read':'');
    const subHtml=ch.completed?`<span class="pmeta-done">✓ Read</span>`:`<span>${esc(rawSub)}</span>`;
    const tapAction=S.selMode
      ? `toggleSel('${esc(ch.key)}')`
      : `openReader('${esc(s.id)}','${esc(ch.key)}')`;
    h+=`<div class="pcard ${isSel?'selected':''}">
      <button style="text-align:left;width:100%" onclick="${tapAction}">
        <div class="pcover-wrap"><img class="pcover ${ch.completed?'dim':''}" loading="lazy" src="${cov}">${newB}${starB}${badge}${selDot}</div>
        <div class="ptitle" style="margin-top:8px">${esc(ch.title)}</div>
      </button>
      <div class="pmeta">${subHtml}<button class="more" onclick="openChapterMenu('${esc(s.id)}','${esc(ch.key)}','${esc(ch.title)}',${ch.completed?1:0},${ch.is_favorite?1:0},${ch.progress>0&&!ch.completed?1:0})">⋯</button></div>
    </div>`;
  }
  return h+'</div>';
}
function renderSeriesChapters(){
  const s=S.series; if(!s) return;
  const allCh=s.chapters||[];
  const chQl=S.chQ.trim().toLowerCase();
  const shownCh=allCh.filter(c=>{
    if(S.gridFilter==='unread' && c.completed) return false;
    if(chQl && !(c.title.toLowerCase().includes(chQl) || (c.chapter_badge||'').toLowerCase().includes(chQl))) return false;
    return true;
  });
  const wrap=$('series-grid-wrap');
  if(wrap) wrap.innerHTML=buildSeriesChaptersHtml(s,shownCh);
  const st=$('series-stats');
  if(st) st.textContent=`${shownCh.length} of ${allCh.length} shown · ${s.completed_count}/${s.total_chapters} read`;
}
function renderSearchResults(){
  const ql=S.q.trim().toLowerCase();
  const list=sectionSeries().filter(s=>!ql||s.name.toLowerCase().includes(ql));
  const el=$('sres'); if(el) el.innerHTML=renderSeriesGrid(list,false);
}
function setArchSub(sub){
  S.archSub=sub;
  if(sub==='mummified') fetchMummified().then(render);
  else render();
}
function hKey(fk,ck){return fk+'\0'+ck;}
function parseHKey(k){const i=k.indexOf('\0');return i>=0?{folder_key:k.slice(0,i),chapter_key:k.slice(i+1)}:null;}
function toggleHistSel(fk,ck){
  const k=hKey(fk,ck);
  if(S.hSelKeys.has(k)) S.hSelKeys.delete(k); else S.hSelKeys.add(k);
  render();
}
function histSelPage(){
  for(const it of ((S.hData&&S.hData.items)||[])){
    S.hSelKeys.add(hKey(it.folder_key,it.chapter_key));
  }
  render();
}
async function histFilterBySelWork(){
  const first=[...S.hSelKeys][0];
  if(!first) return;
  const p=parseHKey(first);
  const hit=((S.hData&&S.hData.items)||[]).find(it=>it.folder_key===p.folder_key&&it.chapter_key===p.chapter_key);
  if(hit){S.hWork=hit.folder_name; S.hVol=''; await fetchHistory(false); render();}
}
async function histBulkMark(completed){
  const items=[...S.hSelKeys].map(parseHKey).filter(Boolean);
  if(!items.length) return;
  await fetch('/api/mark-read',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({items,completed,device:CLIENT_DEVICE})});
  S.hSelKeys.clear(); S.hSelMode=false;
  await refreshHome(); await fetchHistory(true); render();
}
async function histBulkDelete(){
  const items=[...S.hSelKeys].map(parseHKey).filter(Boolean);
  if(!items.length || !confirm(`Remove ${items.length} item(s) from History?`)) return;
  await fetch('/api/history/delete',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({items})});
  S.hSelKeys.clear();
  await fetchHistory(true); render();
}
function exportHistoryWeb(){window.location.href='/api/history/export';}
function triggerImportHistoryWeb(){
  let inp=$('hist-import-in');
  if(!inp){
    inp=document.createElement('input');
    inp.type='file'; inp.accept='.json,application/json'; inp.id='hist-import-in'; inp.style.display='none';
    inp.onchange=async()=>{
      const f=inp.files&&inp.files[0]; if(!f) return;
      const txt=await f.text();
      const r=await fetch('/api/history/import',{method:'POST',headers:{'Content-Type':'application/json'},body:txt});
      const d=await r.json();
      if(d&&d.ok){showToast(`Imported ${d.parsed} (${d.changed} updated)`); await fetchHistory(false); render();}
      else showToast('Import failed');
      inp.value='';
    };
    document.body.appendChild(inp);
  }
  inp.click();
}
let hFilterTimer=null;
function scheduleHistReload(keepPage){
  clearTimeout(hFilterTimer);
  hFilterTimer=setTimeout(async()=>{
    await fetchHistory(keepPage);
    if(S.tab!=='history') return;
    const body=$('hbody');
    const tot=$('htotal');
    if(body && tot){
      const d=S.hData||{items:[],total:0,page:1,per_page:50,total_pages:1,works:[],volumes:[]};
      tot.textContent=String(d.total||0);
      body.innerHTML=buildHistoryBodyHtml(d);
    } else {
      render();
    }
  },180);
}
async function goHistPage(p){S.hPage=p; await fetchHistory(true); render(); window.scrollTo(0,0);}
async function clearHistFilters(){S.hq=''; S.hWork=''; S.hVol=''; S.hNum=''; await fetchHistory(false); render();}
function buildHistoryBodyHtml(d){
  let h=`<div id="hlist">${buildHistoryHtml()}</div>`;
  if(d.total>0){
    const start=(d.page-1)*d.per_page+1;
    const end=Math.min(d.total,d.page*d.per_page);
    h+=`<div class="pager"><span style="font-size:13px;color:var(--muted)">Showing ${start}–${end} of ${d.total}</span>`;
    if(d.total_pages>1){
      h+=`<div class="pager-btns">`;
      h+=`<button class="pager-btn" ${d.page>1?`onclick="goHistPage(${d.page-1})"`:'disabled'}>‹</button>`;
      const nums=[];
      for(let i=1;i<=d.total_pages;i++){
        if(i===1||i===d.total_pages||Math.abs(i-d.page)<=2) nums.push(i);
        else if(nums[nums.length-1]!==0) nums.push(0);
      }
      for(const n of nums){
        if(n===0) h+=`<span style="color:var(--muted);padding:0 4px">…</span>`;
        else h+=`<button class="pager-btn ${n===d.page?'on':''}" onclick="goHistPage(${n})">${n}</button>`;
      }
      h+=`<button class="pager-btn" ${d.page<d.total_pages?`onclick="goHistPage(${d.page+1})"`:'disabled'}>›</button></div>`;
    }
    h+=`</div>`;
  }
  return h;
}
function buildHistoryViewHtml(){
  const d=S.hData||{items:[],total:0,page:1,per_page:50,total_pages:1,works:[],volumes:[]};
  const hasFilters=!!(S.hq||S.hWork||S.hVol||S.hNum);
  let h=`<div class="head-bar"><h1>History <span id="htotal" style="font-size:18px;color:var(--muted);font-weight:500">${d.total||0}</span></h1>`;
  if(hasFilters) h+=`<button class="pill" onclick="clearHistFilters()">Clear Filters</button>`;
  h+=`<button class="pill" onclick="exportHistoryWeb()">Export</button>`;
  h+=`<button class="pill" onclick="triggerImportHistoryWeb()">Import</button>`;
  h+=`<button class="pill ${S.hSelMode?'on acc':''}" onclick="S.hSelMode=!S.hSelMode;if(!S.hSelMode)S.hSelKeys.clear();render()">${S.hSelMode?'Done':'Select'}</button>`;
  h+=`</div>`;

  h+=`<div class="filter-row">
    <input id="hin" class="filter-in" placeholder="Search history…" value="${esc(S.hq)}" oninput="S.hq=this.value;scheduleHistReload(false)" style="min-width:200px;flex:1;max-width:300px">
    <select class="filter-sel" onchange="S.hWork=this.value;S.hVol='';fetchHistory(false).then(render)">
      <option value="">All Works</option>
      ${(d.works||[]).map(w=>`<option value="${esc(w)}" ${S.hWork===w?'selected':''}>${esc(w)}</option>`).join('')}
    </select>
    ${(d.volumes&&d.volumes.length)?`<select class="filter-sel" style="min-width:115px" onchange="S.hVol=this.value;fetchHistory(false).then(render)">
      <option value="">All Volumes</option>
      ${d.volumes.map(vl=>`<option value="${esc(vl)}" ${S.hVol===vl?'selected':''}>Vol ${esc(vl)}</option>`).join('')}
    </select>`:''}
    <input class="filter-in sm" placeholder="Ch #…" value="${esc(S.hNum)}" oninput="S.hNum=this.value;scheduleHistReload(false)">
  </div>`;

  if(S.hSelMode){
    h+=`<div class="sub-bar" style="background:#1c1c1e;padding:10px 12px;border-radius:10px">
      <span style="font-size:13px;font-weight:600;color:${S.hSelKeys.size?'var(--accent)':'var(--muted)'}">${S.hSelKeys.size} selected</span>
      <button class="pill sm" onclick="histSelPage()">Select Page</button>
      ${S.hSelKeys.size?`<button class="pill sm acc" onclick="histFilterBySelWork()">Filter by Work</button>
      <button class="pill sm" onclick="histBulkMark(true)">Mark Read</button>
      <button class="pill sm" onclick="histBulkMark(false)">Mark Unread</button>
      <button class="pill sm" style="color:#ff6961" onclick="histBulkDelete()">Remove</button>
      <button class="pill sm" onclick="S.hSelKeys.clear();render()">Clear</button>`:''}
    </div>`;
  }

  h+=`<div id="hbody">${buildHistoryBodyHtml(d)}</div>`;
  return h;
}
function buildHistoryHtml(){
  const list=(S.hData&&S.hData.items)||[];
  if(!list.length) return '<div class="empty">No matching history.</div>';
  return list.map(it=>{
    const cov=it.thumb_file
      ? `/api/history-thumb/${encodeURIComponent(it.thumb_file)}`
      : (it.series_id?`/api/chapter-cover/${esc(it.series_id)}/${encodeURIComponent(it.chapter_key)}`:'');
    const img=cov?`<img class="hist-thumb" loading="lazy" src="${cov}" onerror="this.style.visibility='hidden'">`:`<div class="hist-thumb"></div>`;
    const badge=it.chapter_badge?it.chapter_badge+' · ':'';
    const st=it.completed
      ? `<span class="hdone">✓ ${esc(badge)}Read</span>`
      : `<span class="haccent">${esc(badge)}${it.total_pages?Math.round(((it.page+1)/it.total_pages)*100)+'% · ':''}P.${it.page+1}</span>`;
    const isSel=S.hSelKeys.has(hKey(it.folder_key,it.chapter_key));
    const check=S.hSelMode?`<div class="hist-check ${isSel?'on':''}">${isSel?'✓':''}</div>`:'';
    const click=S.hSelMode
      ? `onclick="toggleHistSel('${esc(it.folder_key)}','${esc(it.chapter_key)}')"`
      : (it.exists&&it.series_id?`onclick="openReader('${esc(it.series_id)}','${esc(it.chapter_key)}')"`:'');
    const del=it.exists?'':'<span class="tag-del">Deleted</span>';
    return `<button class="hist-row ${isSel?'selected':''}" ${click}>${check}${img}<div class="hmeta"><div class="htitle">${esc(it.chapter_title)}</div><div class="hsub">${esc(it.folder_name)}</div><div class="hsub">${esc(it.when)}</div></div>${st}${del}</button>`;
  }).join('');
}
function renderHistoryList(){const el=$('hlist');if(el)el.innerHTML=buildHistoryHtml();}
function renderSeriesGrid(list,isArch){
  if(!list.length) return '<div class="empty">No items found.</div>';
  return '<div class="pgrid">'+list.map(s=>`<div class="pcard">
    <button style="text-align:left;width:100%" onclick="openSeries('${esc(s.id)}','right')">
      <div class="pcover-wrap"><img class="pcover" loading="lazy" src="/api/cover/${esc(s.id)}">${s.is_favorite?'<div class="star">★</div>':''}</div>
      <div class="ptitle" style="margin-top:8px">${esc(s.name)}</div>
    </button>
    <div class="pmeta"><span>${s.completed_count}/${s.total_chapters} read</span><button class="more" onclick="openSeriesMenu('${esc(s.id)}','${esc(s.name)}',${s.is_favorite?1:0},${isArch?1:0},${s.is_pinned?1:0})">⋯</button></div>
  </div>`).join('')+'</div>';
}

/* Selection */
function toggleSel(k){if(S.selKeys.has(k))S.selKeys.delete(k);else S.selKeys.add(k);render();}
function selAll(){if(!S.series)return;S.series.chapters.filter(c=>!c.is_folder).forEach(c=>S.selKeys.add(c.key));render();}
async function bulkMark(completed){
  if(!S.series||!S.selKeys.size) return;
  await fetch('/api/mark-read',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:S.series.id,ch_keys:[...S.selKeys],completed,device:CLIENT_DEVICE})});
  S.selMode=false; S.selKeys.clear();
  await refreshHome();
  await openSeries(S.series.id,'',true,true);
}

/* Modals / Action Sheets */
function closeModal(){$('modal-root').innerHTML='';}
function openSeriesMenu(sid,name,isFav,isArch,isPinned){
  $('modal-root').innerHTML=`<div class="backdrop" onclick="if(event.target===this)closeModal()"><div class="sheet">
    <div class="sheet-title">${esc(name)}</div>
    <div class="sheet-sub">Series</div>
    <button class="sheet-btn" onclick="togglePin('${esc(sid)}')">${isPinned?'Unpin from Sidebar':'Pin to Sidebar'}<span>${isPinned?'×':'📌'}</span></button>
    <button class="sheet-btn" onclick="toggleFav('${esc(sid)}','')">${isFav?'Remove from Favorites':'Add to Favorites'}<span>★</span></button>
    <button class="sheet-btn" onclick="toggleArchive('${esc(sid)}')">${isArch?'Unarchive Series':'Archive Series'}<span>▣</span></button>
    <button class="sheet-btn acc" onclick="openDownloadSheet('${esc(sid)}','${esc(name)}')">Download Series (iPad / iOS)<span>↓</span></button>
    <button class="sheet-btn danger" onclick="hideItem('${esc(sid)}','')">Hide Series<span>✕</span></button>
    <button class="sheet-btn" onclick="closeModal()">Cancel</button>
  </div></div>`;
}
function openChapterMenu(sid,ckey,title,isDone,isFav,inProg){
  $('modal-root').innerHTML=`<div class="backdrop" onclick="if(event.target===this)closeModal()"><div class="sheet">
    <div class="sheet-title">${esc(title)}</div>
    <div class="sheet-sub">Chapter / Volume</div>
    ${isDone?'':`<button class="sheet-btn" onclick="markOne('${esc(sid)}','${esc(ckey)}',1)">Mark as Read<span>✓</span></button>`}
    ${(isDone||inProg)?`<button class="sheet-btn" onclick="markOne('${esc(sid)}','${esc(ckey)}',0)">Mark as Unread<span>↺</span></button>`:''}
    <button class="sheet-btn" onclick="toggleFav('${esc(sid)}','${esc(ckey)}')">${isFav?'Remove from Favorites':'Add to Favorites'}<span>★</span></button>
    <a class="sheet-btn acc" href="/api/download/${esc(sid)}/${encodeURIComponent(ckey)}" download onclick="closeModal()">Download<span>↓</span></a>
    <button class="sheet-btn" onclick="hideItem('${esc(sid)}','${esc(ckey)}')">Hide<span>◌</span></button>
    <button class="sheet-btn danger" onclick="deleteChapter('${esc(sid)}','${esc(ckey)}','${esc(title)}')">Delete<span>🗑</span></button>
    <button class="sheet-btn" onclick="closeModal()">Cancel</button>
  </div></div>`;
}
function openMumMenu(id,title){
  $('modal-root').innerHTML=`<div class="backdrop" onclick="if(event.target===this)closeModal()"><div class="sheet">
    <div class="sheet-title">${esc(title)}</div>
    <div class="sheet-sub">Mummified (Independent Copy)</div>
    <button class="sheet-btn acc" onclick="closeModal();openMummifiedReader('${esc(id)}')">Read<span>›</span></button>
    <a class="sheet-btn" href="/api/mummified/${esc(id)}/download" download onclick="closeModal()">Download<span>↓</span></a>
    <button class="sheet-btn danger" onclick="deleteMummified('${esc(id)}','${esc(title)}')">Delete from Mummified<span>🗑</span></button>
    <button class="sheet-btn" onclick="closeModal()">Cancel</button>
  </div></div>`;
}
async function deleteMummified(id,title){
  if(!confirm(`Delete mummified copy "${title}"?`)) return;
  closeModal();
  await fetch('/api/mummified/delete',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({id})});
  await refreshHome(); await fetchMummified(); render();
}
async function markOne(sid,ckey,done){
  closeModal();
  await fetch('/api/mark-read',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:sid,ch_keys:[ckey],completed:!!done,device:CLIENT_DEVICE})});
  await refreshHome();
  if(S.tab==='series'&&S.series) await openSeries(S.series.id,'',true,true); else render();
}
async function toggleFav(sid,ckey){
  closeModal();
  await fetch('/api/favorite',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:sid,ch_key:ckey||null})});
  await refreshHome();
  if(S.tab==='series'&&S.series) await openSeries(S.series.id,'',true,true); else render();
}
async function toggleArchive(sid){
  closeModal();
  await fetch('/api/archive',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:sid})});
  await refreshHome();
  go(S.tab==='archive'?'archive':'home',true);
}
async function hideItem(sid,ckey){
  closeModal();
  await fetch('/api/hide',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:sid,ch_key:ckey||null,hidden:true})});
  await refreshHome();
  if(ckey&&S.tab==='series'&&S.series) await openSeries(S.series.id,'',true,true); else go('home',true);
}
async function deleteChapter(sid,ckey,title){
  if(!confirm(`Move "${title}" to Trash?`)) return;
  closeModal();
  await fetch('/api/delete',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:sid,ch_key:ckey})});
  await refreshHome();
  if(S.tab==='series'&&S.series) await openSeries(S.series.id,'',true,true); else render();
}
async function openDownloadSheet(sid,name){
  $('modal-root').innerHTML=`<div class="backdrop" onclick="if(event.target===this)closeModal()"><div class="sheet"><div class="sheet-title">Preparing download…</div></div></div>`;
  const r=await fetch(`/api/series/${encodeURIComponent(sid)}/download-plan`);
  const plan=await r.json();
  let btns='';
  for(const pt of (plan.parts||[])){
    btns+=`<a class="sheet-btn acc" href="/api/download-bundle/${esc(sid)}?start=${pt.start}&end=${pt.end}" download onclick="closeModal()">${esc(pt.label)} (${pt.chapter_count} ch)<span>${fmtSz(pt.size_bytes)} ↓</span></a>`;
  }
  if((plan.parts||[]).length>1){
    btns+=`<a class="sheet-btn" href="/api/download-bundle/${esc(sid)}?start=0&end=${Math.max(0,plan.total_chapters-1)}" download onclick="closeModal()">Full Series ZIP (Large)<span>${fmtSz(plan.total_size_bytes)} ↓</span></a>`;
  }
  $('modal-root').innerHTML=`<div class="backdrop" onclick="if(event.target===this)closeModal()"><div class="sheet">
    <div class="sheet-title">Download ${esc(name)}</div>
    <div class="sheet-sub">Uncompressed ZIPs for iPad / iOS Files & Panels (${plan.total_chapters} chapters · ${fmtSz(plan.total_size_bytes)})</div>
    ${btns}
    <button class="sheet-btn" onclick="closeModal()">Close</button>
  </div></div>`;
}
function openReaderSettings(){
  const r=S.reader; if(!r) return;
  const isMum=!!r.isMummified;
  const isMummifiedNow=!!r.is_mummified;
  $('modal-root').innerHTML=`<div class="backdrop" onclick="if(event.target===this)closeModal()"><div class="sheet">
    <div class="sheet-title">Reader Settings</div>
    <div class="sheet-sub">${esc(r.title)}</div>
    ${!isMum?`<button class="rset-toggle" onclick="toggleEndless()"><span>Endless Reading</span><span class="sw ${S.endless?'on':''}">${S.endless?'ON':'OFF'}</span></button>`:''}
    <button class="rset-toggle" onclick="closeModal();toggleMode()"><span>Reading Mode</span><span class="sw on">${S.mode==='scroll'?'Scroll':'Paged'}</span></button>
    ${S.mode==='scroll'?`<button class="rset-toggle" onclick="cycleFit();openReaderSettings()"><span>Width Fit</span><span class="sw on">${S.fitMode==='fit'?'Fit':S.fitMode==='wide'?'Wide':'Full'}</span></button>`:`
    <button class="rset-toggle" onclick="toggleDirection();openReaderSettings()"><span>Direction</span><span class="sw on">${S.dir.toUpperCase()}</span></button>
    <button class="rset-toggle" onclick="toggleSpread();openReaderSettings()"><span>Spread</span><span class="sw on">${S.spreadPref==='single'?'1P':S.spreadPref==='spread'?'2P':'Auto'}</span></button>`}
    ${!isMum?`<button class="sheet-btn acc" onclick="mummifyCurrentChapter()"><span>${isMummifiedNow?'Mummify Chapter (Mummified ✓)':'Mummify Chapter'}</span><span>+</span></button>
    <button class="sheet-btn" onclick="markCurrentChapterUnread()"><span>Mark as Unread</span><span>↺</span></button>`:''}
    <button class="sheet-btn" onclick="openReaderHelp()"><span>Controls Guide</span><span>?</span></button>
    <button class="sheet-btn" onclick="closeModal()">Done</button>
  </div></div>`;
}
function toggleEndless(){
  S.endless=!S.endless;
  localStorage.setItem('av_endless',S.endless?'1':'0');
  showToast(S.endless?'Endless Reading ON (this device)':'Endless Reading OFF (this device)');
  openReaderSettings();
  if(S.reader && S.mode==='scroll') renderReader();
}
async function mummifyCurrentChapter(){
  const r=S.reader; if(!r||r.isMummified) return;
  closeModal();
  showToast('Mummifying...');
  try{
    const resp=await fetch('/api/mummify',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:r.sid,ch_key:r.key})});
    const d=await resp.json();
    if(d&&d.ok){
      r.is_mummified=true;
      showToast('Chapter Mummified ✓');
    } else {
      showToast('Mummify failed');
    }
  }catch(_){showToast('Mummify failed');}
}
async function markCurrentChapterUnread(){
  const r=S.reader; if(!r||r.isMummified) return;
  closeModal();
  clearTimeout(progTimer);
  r.skipProgressOnClose=true;
  await fetch('/api/mark-read',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:r.sid,ch_keys:[r.key],completed:false,device:CLIENT_DEVICE})});
  showToast('Marked as Unread');
  closeReader();
}
function openReaderHelp(){
  const isScroll=S.mode==='scroll';
  const dirLbl=S.dir==='rtl'?'Right → Left (Manga)':'Left → Right';
  const nextSide=S.dir==='rtl'?'Left':'Right';
  const prevSide=S.dir==='rtl'?'Right':'Left';
  const rows=isScroll?[
    ['↕','Scroll','Swipe or wheel vertically to read continuously.'],
    ['🤏','Pinch Zoom','Two-finger GPU pinch from 0.45× to 3.0× with zero squish or jump.'],
    ['👆','Double Tap / Click','Toggle Fit / Full Width / 2.0× smoothly at the tapped spot.'],
    ['☰','Single Tap','Show or hide the top and bottom controls.'],
  ]:[
    ['👆','Tap Zones',`${prevSide} 25%: Prev · Center 50%: Menu · ${nextSide} 25%: Next.`],
    ['👋','Swipe','Slide horizontally to turn pages (1:1 finger tracking).'],
    ['🤏','Pinch & Pan','Pinch 0.5×–4.0× at focal point. Drag to pan with inertia; pull past edge to turn page.'],
    ['⚡','Double Tap','Zoom 2.0× at the tapped spot, or tap again to reset.'],
    ['⌨','Keyboard','Arrows turn pages · Space next · +/- zoom · Esc reset/close.'],
  ];
  $('modal-root').innerHTML=`<div class="backdrop" onclick="if(event.target===this)closeModal()"><div class="sheet">
    <div class="sheet-title">Reader Controls</div>
    <div class="sheet-sub">${isScroll?'Scroll Mode':`Paged Mode · ${dirLbl} · ${effectiveSpread()?'Spread':'Single'}`}</div>
    ${rows.map(r=>`<div class="help-row"><div class="help-ico">${r[0]}</div><div><div class="help-lbl">${r[1]}</div><div class="help-desc">${r[2]}</div></div></div>`).join('')}
    <button class="sheet-btn acc" onclick="closeModal()">Got it</button>
  </div></div>`;
}

/* =====================================================================
   Battle-Tested Web Reader Engine (ported from tokagemushi/manga-viewer)
   - Per-session AbortController (zero listener leaks)
   - Safari gesture* suppression
   - Scroll Mode: aspect-ratio lock (zero squish) + two-phase GPU pinch
   - Paged Mode: 3-slot sliding track, RTL/LTR, Spread, momentum inertia,
     spring bounce-back, edge-overscroll page turn, fullscreen & help
   ===================================================================== */
let progTimer=null, scrollHandler=null;
function showReaderSyncBanner(kind,data){
  dismissReaderSyncBanner();
  const root=$('reader-root'); if(!root || !S.reader) return;
  const el=document.createElement('div');
  el.id='rsync-banner';
  el.className='rsync-banner';
  if(kind==='stale'&&data){
    const dev=data.last_device||'Another device';
    const chLbl=data.resume_chapter_num||data.last_chapter_num||data.resume_chapter_title||'';
    const pgTxt=data.last_finished&&data.resume_chapter_key!==data.last_chapter_key
      ? `Next: Ch ${chLbl}`
      : `Ch ${chLbl}${data.resume_page>0?` (P.${data.resume_page+1})`:''}`;
    el.innerHTML=`<span class="rsync-msg">${esc(dev)} read further · ${esc(pgTxt)}</span>
      <button class="rsync-act" onclick="jumpToSyncedProgress()">Jump</button>
      <button class="rsync-dim" onclick="stayAtStaleChapter()">Stay Here</button>`;
  } else if(kind==='peek'&&data){
    el.innerHTML=`<span class="rsync-msg">Peeking ahead · Progress kept at Ch ${esc(data)}</span>
      <button class="rsync-act" onclick="promoteCurrentToFrontier()">Move Here</button>
      <button class="rsync-dim" onclick="dismissReaderSyncBanner()">Keep</button>`;
  } else {
    return;
  }
  root.appendChild(el);
}
function dismissReaderSyncBanner(){
  const el=$('rsync-banner'); if(el) el.remove();
}
function jumpToSyncedProgress(){
  const r=S.reader; if(!r||!r.staleSync) return;
  const d=r.staleSync;
  dismissReaderSyncBanner();
  if(d.resume_chapter_key && d.resume_chapter_key!==r.key){
    r.skipProgressOnClose=true;
    r.staleSync=null;
    openReader(r.sid,d.resume_chapter_key);
    return;
  }
  r.staleSync=null;
  r.sessionAt=d.series_updated_at||r.sessionAt;
  const p=Math.max(0,Math.min(Math.max(0,(r.page_count||1)-1),Number(d.resume_page)||0));
  onScrubPage(p);
}
function stayAtStaleChapter(){
  const r=S.reader; if(!r) return;
  const d=r.staleSync;
  r.staleSync=null;
  if(d&&d.series_updated_at) r.sessionAt=d.series_updated_at;
  dismissReaderSyncBanner();
  showToast('Staying on current chapter');
}
function promoteCurrentToFrontier(){
  const r=S.reader; if(!r||r.isMummified) return;
  dismissReaderSyncBanner();
  r.isPeekAhead=false;
  r.staleSync=null;
  sendProgress(false,true);
  showToast('Reading progress moved here');
}
async function checkReaderCrossDeviceSync(){
  const r=S.reader;
  if(document.hidden || !r || r.isMummified || r.staleSync) return;
  const now=Date.now();
  if(now-(r.lastSyncCheckAt||0)<2000) return;
  r.lastSyncCheckAt=now;
  try{
    const resp=await fetch(`/api/series/${encodeURIComponent(r.sid)}/sync-status`);
    if(!resp.ok) return;
    const d=await resp.json();
    if(!S.reader || S.reader.sid!==r.sid || S.reader.isMummified) return;
    if(d && d.series_updated_at>(S.reader.sessionAt||0) && d.last_session_id!==CLIENT_SESSION_ID){
      const diffCh=d.resume_chapter_key && d.resume_chapter_key!==S.reader.key;
      const furtherSame=d.resume_chapter_key===S.reader.key && (Number(d.resume_page)||0)>(S.reader.page||0)+1;
      if(diffCh||furtherSame){
        S.reader.staleSync=d;
        showReaderSyncBanner('stale',d);
      }
    }
  }catch(_){}
}
function sendProgress(beacon,forceSetCurrent){
  if(!S.reader || S.reader.isMummified || S.reader.skipProgressOnClose) return;
  const r=S.reader;
  if(r.staleSync && !forceSetCurrent) return;
  const done=r.page_count>0 && r.page>=r.page_count-1;
  const body=JSON.stringify({
    series_id:r.sid,
    ch_key:r.key,
    page:r.page,
    total_pages:r.page_count,
    completed:done,
    device:CLIENT_DEVICE,
    client_session_at:r.sessionAt||0,
    session_id:CLIENT_SESSION_ID,
    force_set_current:!!forceSetCurrent
  });
  if(beacon && navigator.sendBeacon){
    navigator.sendBeacon('/api/progress',new Blob([body],{type:'application/json'}));
  } else {
    fetch('/api/progress',{method:'POST',headers:{'Content-Type':'application/json'},body})
      .then(res=>res.ok?res.json():null)
      .then(d=>{
        if(!d || !S.reader || S.reader.sid!==r.sid) return;
        if(d.stale && d.latest){
          S.reader.staleSync=d.latest;
          showReaderSyncBanner('stale',d.latest);
        } else if(d.ok && d.series_updated_at){
          S.reader.sessionAt=Math.max(S.reader.sessionAt||0,d.series_updated_at);
        }
      }).catch(()=>{});
  }
}
function scheduleProgress(){clearTimeout(progTimer);progTimer=setTimeout(()=>sendProgress(false,false),600);}
window.addEventListener('beforeunload',()=>sendProgress(true,false));

function stopPagedMomentum(){
  if(S.momentumId){cancelAnimationFrame(S.momentumId);S.momentumId=0;}
  if(S.bounceId){cancelAnimationFrame(S.bounceId);S.bounceId=0;}
}
function teardownReaderListeners(){
  stopPagedMomentum();
  if(S.readerAC){try{S.readerAC.abort();}catch(_){} S.readerAC=null;}
  if(scrollHandler){
    const vp=$('rsc-vp');
    if(vp) vp.removeEventListener('scroll',scrollHandler);
    scrollHandler=null;
  }
}
function releaseReaderImages(){
  if(S.io){S.io.disconnect();S.io=null;}
  if(S.preloadImgs){
    for(const img of S.preloadImgs.values()){img.src='';}
    S.preloadImgs.clear();
  }
  document.querySelectorAll('#reader-root img').forEach(img=>{
    img.src='';
    img.removeAttribute('src');
  });
}

/* Spread slot builder (firstPageSingle = true) */
function effectiveSpread(){
  if(S.spreadPref==='spread') return true;
  if(S.spreadPref==='auto') return window.innerWidth>window.innerHeight && window.innerWidth>=900;
  return false;
}
function buildSlots(pageCount){
  const slots=[];
  const useSpread=effectiveSpread();
  if(!useSpread){
    for(let i=0;i<pageCount;i++) slots.push({pages:[i],spread:false});
    return slots;
  }
  if(pageCount>0) slots.push({pages:[0],spread:false});
  for(let i=1;i<pageCount;i+=2){
    if(i+1<pageCount) slots.push({pages:[i,i+1],spread:true});
    else slots.push({pages:[i],spread:true});
  }
  return slots;
}
function findSlotForPage(pageIdx){
  for(let i=0;i<S.slots.length;i++){
    if(S.slots[i].pages.includes(pageIdx)) return i;
  }
  return 0;
}

function preloadPagedNeighbors(slotIdx){
  if(!S.reader || S.mode!=='paged') return;
  const r=S.reader;
  const want=new Set();
  for(let s=slotIdx-2;s<=slotIdx+3;s++){
    if(s>=0 && s<S.slots.length){
      for(const p of S.slots[s].pages) want.add(p);
    }
  }
  for(const idx of want){
    if(!S.preloadImgs.has(idx)){
      const im=new Image();
      im.decoding='async';
      im.src=readerPageUrl(r,idx);
      S.preloadImgs.set(idx,im);
    }
  }
  for(const [k,im] of [...S.preloadImgs.entries()]){
    if(!want.has(k)){im.src='';S.preloadImgs.delete(k);}
  }
}

function warmScrollWindow(centerPage){
  if(S.isZooming) return;
  const sc=$('rsc');
  if(!sc || !S.reader) return;
  const imgs=sc.querySelectorAll('img');
  for(let i=0;i<imgs.length;i++){
    const img=imgs[i];
    const dist=Math.abs(i-centerPage);
    if(i>=centerPage-3 && i<=centerPage+6){
      if(!img.getAttribute('src') && img.dataset.src){
        img.setAttribute('src',img.dataset.src);
      }
    } else if(dist>12 && img.getAttribute('src')){
      img.src='';
      img.removeAttribute('src');
    }
  }
}

/* Scroll Mode layout-width helpers */
function scrollBaseWidth(vp){
  const vw=vp.clientWidth||window.innerWidth;
  if(S.hFit || S.fitMode==='full') return vw;
  if(S.fitMode==='wide') return Math.min(vw,1280);
  return Math.min(vw,960);
}
function commitScrollWidth(nextZoom,anchorImg,fracY,docX,startW,focusClientX,focusClientY){
  const vp=$('rsc-vp'), sc=$('rsc');
  if(!vp||!sc) return;
  const vw=vp.clientWidth||window.innerWidth;
  const vh=vp.clientHeight||window.innerHeight;
  const fx=(focusClientX==null)?vw/2:focusClientX;
  const fy=(focusClientY==null)?vh/2:focusClientY;

  nextZoom=Math.max(0.45,Math.min(3.0,nextZoom));
  const targetW=Math.max(180,Math.round(scrollBaseWidth(vp)*nextZoom));

  S.isZooming=true;
  S.scrollZoom=nextZoom;
  sc.style.transition='none';
  sc.style.transform='';
  sc.style.transformOrigin='0 0';
  sc.style.willChange='';
  sc.style.width=targetW+'px';
  vp.style.overflowX=(targetW>vw+2)?'auto':'hidden';

  if(anchorImg){
    vp.scrollTop=Math.max(0,anchorImg.offsetTop+fracY*anchorImg.offsetHeight-fy);
  }
  if(targetW>vw+2 && startW>0){
    const newDocX=docX*(targetW/startW);
    vp.scrollLeft=Math.max(0,Math.min(targetW-vw,newDocX-fx));
  } else {
    vp.scrollLeft=0;
  }
  requestAnimationFrame(()=>{S.isZooming=false;});
}
function snapshotScrollAnchor(vp,sc,fx,fy){
  const imgs=sc.querySelectorAll('img');
  const probeY=vp.scrollTop+fy;
  let anchorImg=imgs[0]||null;
  for(let i=0;i<imgs.length;i++){
    if(imgs[i].offsetTop<=probeY) anchorImg=imgs[i]; else break;
  }
  const fracY=anchorImg?(probeY-anchorImg.offsetTop)/Math.max(1,anchorImg.offsetHeight):0;
  const rect=sc.getBoundingClientRect();
  const docX=Math.max(0,Math.min(sc.offsetWidth||1,fx-rect.left));
  const docY=Math.max(0,fy-rect.top);
  return {anchorImg,fracY,docX,docY,startW:sc.offsetWidth||window.innerWidth};
}
function animateScrollZoom(targetZoom,fx,fy,forceHFit){
  const vp=$('rsc-vp'), sc=$('rsc');
  if(!vp||!sc) return;
  const vw=vp.clientWidth||window.innerWidth;
  const vh=vp.clientHeight||window.innerHeight;
  fx=(fx==null)?vw/2:fx;
  fy=(fy==null)?vh/2:fy;
  const snap=snapshotScrollAnchor(vp,sc,fx,fy);
  const vpRect=vp.getBoundingClientRect();
  const curRect=sc.getBoundingClientRect();
  if(typeof forceHFit==='boolean') S.hFit=forceHFit;
  const nextW=Math.max(180,Math.round(scrollBaseWidth(vp)*Math.max(0.45,Math.min(3.0,targetZoom))));
  const scaleRatio=nextW/Math.max(1,snap.startW);

  // Compute exact final X & Y simultaneously so zooming out glides diagonally into Fit with ZERO snap!
  const targetLeft=(nextW<=vw+2)
    ? vpRect.left+(vw-nextW)/2
    : vpRect.left-Math.max(0,Math.min(nextW-vw,snap.docX*scaleRatio-fx));
  const scaledDocH=Math.max(0,sc.scrollHeight*scaleRatio);
  const desiredScrollTop=snap.anchorImg
    ? Math.max(0,(snap.anchorImg.offsetTop+snap.fracY*snap.anchorImg.offsetHeight)*scaleRatio-fy)
    : Math.max(0,snap.docY*scaleRatio-fy);
  const maxScrollTop=Math.max(0,scaledDocH-vh);
  const finalScrollTop=Math.min(maxScrollTop,desiredScrollTop);
  const targetTop=vpRect.top-finalScrollTop;

  const tx=targetLeft-curRect.left;
  const ty=targetTop-curRect.top;

  S.isZooming=true;
  sc.style.transformOrigin='0 0';
  sc.style.willChange='transform';
  sc.style.transition='transform .2s cubic-bezier(.22,1,.36,1)';
  sc.style.transform=`translate3d(${tx}px,${ty}px,0) scale(${scaleRatio})`;

  let done=false;
  const finish=()=>{
    if(done) return; done=true;
    commitScrollWidth(targetZoom,snap.anchorImg,snap.fracY,snap.docX,snap.startW,fx,fy);
  };
  sc.addEventListener('transitionend',finish,{once:true});
  setTimeout(finish,240);

  const btn=$('fit-btn');
  if(btn) btn.textContent=S.hFit?'Fit W':S.fitMode==='fit'?'Fit':S.fitMode==='wide'?'Wide':'Full';
}
function cycleFit(){
  const nextMode=S.fitMode==='fit'?'wide':S.fitMode==='wide'?'full':'fit';
  S.fitMode=nextMode;
  localStorage.setItem('av_fit',nextMode);
  animateScrollZoom(1,null,null,false);
}
function toggleScrollDoubleTap(fx,fy){
  const vp=$('rsc-vp'), sc=$('rsc');
  if(!vp||!sc) return;
  const vw=vp.clientWidth||window.innerWidth;
  if(Math.abs(S.scrollZoom-1)>0.06){
    animateScrollZoom(1,fx,fy,false);
  } else if(!S.hFit && sc.offsetWidth<vw-16){
    animateScrollZoom(1,fx,fy,true);
  } else {
    animateScrollZoom(2.0,fx,fy,true);
  }
}

async function openMummifiedReader(id){
  const res=await fetch(`/api/mummified/${encodeURIComponent(id)}/info`);
  if(!res.ok){showToast('Could not open mummified chapter');return;}
  const info=await res.json();
  if(!S.reader){
    S.savedScrollY=window.scrollY;
    pushAppHistory({type:'reader',mumId:id});
  }
  teardownReaderListeners();
  releaseReaderImages();
  S.reader={sid:'__mum__',key:id,...info,page:0,isMummified:true,mumId:id};
  S.readingPage=0;
  S.hud=true;
  S.hFit=false;
  S.scrollZoom=1;
  S.pz={scale:1,tx:0,ty:0};
  document.documentElement.style.overflow='hidden';
  document.body.style.overflow='hidden';
  $('app-shell').style.display='none';
  applyHomeBg();
  renderReader();
}
function readerPageUrl(r,i){
  if(r&&r.isMummified) return `/api/mummified/${encodeURIComponent(r.mumId)}/page/${i}`;
  return pageUrl(r.sid,encodeURIComponent(r.key),i);
}

async function openReader(sid,key){
  const res=await fetch(`/api/read/${esc(sid)}/${encodeURIComponent(key)}/info`);
  if(!res.ok) return;
  const info=await res.json();
  if(!S.reader){
    S.savedScrollY=window.scrollY;
    pushAppHistory({type:'reader',sid,key});
  }
  teardownReaderListeners();
  releaseReaderImages();
  S.reader={
    sid,
    key,
    ...info,
    page:info.page||0,
    sessionAt:info.series_updated_at||0,
    staleSync:null,
    isPeekAhead:!!info.is_peek_ahead,
    lastSyncCheckAt:Date.now()
  };
  S.readingPage=S.reader.page;
  S.hud=true;
  S.hFit=false;
  S.scrollZoom=1;
  S.pz={scale:1,tx:0,ty:0};
  document.documentElement.style.overflow='hidden';
  document.body.style.overflow='hidden';
  $('app-shell').style.display='none';
  applyHomeBg();
  renderReader();
}
function closeReader(fromPop){
  teardownReaderListeners();
  sendProgress(true);
  releaseReaderImages();
  S.endlessChs=[]; S.endlessGlobalImgs=[]; S.endlessLoading=false; S.endlessActiveChIdx=0;
  if(S.isPseudoFs){S.isPseudoFs=false;document.body.classList.remove('pseudo-fs');}
  if(document.fullscreenElement||document.webkitFullscreenElement){
    try{(document.exitFullscreen||document.webkitExitFullscreen).call(document);}catch(_){}
  }
  S.reader=null;
  $('reader-root').innerHTML='';
  document.documentElement.style.overflow='';
  document.body.style.overflow='';
  $('app-shell').style.display='';
  window.scrollTo(0,S.savedScrollY||0);
  if(!fromPop && history.state && history.state.type==='reader'){try{history.back();}catch(_){}}
  triggerViewAnim('left');
  applyHomeBg();
  refreshHome().then(async()=>{
    if(S.series) await openSeries(S.series.id,'left',true,true);
    else {
      if(S.tab==='history') await fetchHistory(true);
      if(S.tab==='archive') await fetchMummified();
      render();
    }
  });
}
function toggleHud(){S.hud=!S.hud;document.querySelectorAll('.rhud-top,.rhud-bot').forEach(el=>el.classList.toggle('hide',!S.hud));}
function toggleMode(){
  S.mode=S.mode==='scroll'?'paged':'scroll';
  localStorage.setItem('av_mode',S.mode);
  S.pz={scale:1,tx:0,ty:0}; S.scrollZoom=1;
  renderReader();
}
function toggleDirection(){
  S.dir=S.dir==='rtl'?'ltr':'rtl';
  localStorage.setItem('av_dir',S.dir);
  showToast(S.dir==='rtl'?'Right-to-Left (Manga)':'Left-to-Right');
  if(S.mode==='paged') renderReader();
}
function toggleSpread(){
  S.spreadPref=S.spreadPref==='single'?'spread':S.spreadPref==='spread'?'auto':'single';
  localStorage.setItem('av_spread',S.spreadPref);
  const lbl=S.spreadPref==='single'?'Single Page':S.spreadPref==='spread'?'Two-Page Spread':'Auto Spread';
  showToast(lbl);
  if(S.mode==='paged') renderReader();
}

function isWebEndlessActive(){
  return !!(S.reader && S.mode==='scroll' && S.endless && !S.reader.isMummified);
}
function warmEndlessWindow(centerG){
  if(S.isZooming) return;
  const imgs=S.endlessGlobalImgs;
  if(!imgs||!imgs.length) return;
  for(let i=0;i<imgs.length;i++){
    const img=imgs[i];
    if(!img || !img.isConnected) continue;
    const dist=Math.abs(i-centerG);
    if(i>=centerG-3 && i<=centerG+6){
      if(!img.getAttribute('src') && img.dataset.src){
        img.setAttribute('src',img.dataset.src);
      }
    } else if(dist>12 && img.getAttribute('src')){
      img.src='';
      img.removeAttribute('src');
    }
  }
}
function collapseOldEndlessChapters(activeChIdx){
  const sc=$('rsc');
  if(!sc) return;
  for(let i=0;i<S.endlessChs.length;i++){
    const ch=S.endlessChs[i];
    if(i < activeChIdx-4 && !ch.collapsed && ch.el && ch.el.isConnected){
      const h=ch.el.offsetHeight;
      if(h>0){
        ch.collapsed=true;
        ch.collapsedH=h;
        ch.el.querySelectorAll('img').forEach(im=>{im.src='';im.removeAttribute('src');if(S.io)S.io.unobserve(im);});
        ch.el.innerHTML='';
        ch.el.style.height=h+'px';
      }
    }
  }
}
function syncEndlessHudControls(ch){
  if(!ch) return;
  const numLbl=ch.chapter_num||ch.title;
  const tEl=document.querySelector('.rhud-title'); if(tEl) tEl.textContent=ch.title;
  const bEl=$('rpage-lbl'); if(bEl) bEl.textContent=numLbl;
  const pBtn=$('rend-prev');
  if(pBtn){
    if(ch.prev_key){
      pBtn.disabled=false;
      pBtn.onclick=()=>openReader(ch.sid,ch.prev_key);
    } else {
      pBtn.disabled=true;
      pBtn.onclick=null;
    }
  }
  const nBtn=$('rend-next');
  if(nBtn){
    if(ch.next_key){
      nBtn.disabled=false;
      nBtn.onclick=()=>openReader(ch.sid,ch.next_key);
    } else {
      nBtn.disabled=true;
      nBtn.onclick=null;
    }
  }
}
function buildEocInnerHtml(ch,isEndless){
  if(ch.isMummified){
    return `<div class="eoc-title">End of Mummified Chapter</div>
      <div class="eoc-ch">${esc(ch.title)}</div>
      <button class="pill" style="margin-top:6px" onclick="closeReader()">Back to Archive</button>`;
  }
  if(!ch.next_key){
    return `<div class="eoc-title">The End</div>
      <div class="eoc-ch">${esc(ch.title)}</div>
      <div class="eoc-btns">
        ${ch.prev_key?`<button class="eoc-btn" onclick="openReader('${esc(ch.sid)}','${esc(ch.prev_key)}')">← Previous Chapter</button>`:''}
        <button class="eoc-btn primary" onclick="closeReader()">Back to Series</button>
      </div>`;
  }
  return `<div class="eoc-title">End of Chapter</div>
    <div class="eoc-ch">${esc(ch.title)}</div>
    <div class="eoc-btns">
      <button class="eoc-btn" ${ch.prev_key?`onclick="openReader('${esc(ch.sid)}','${esc(ch.prev_key)}')"`:'disabled'}>← Previous Chapter</button>
      <button class="eoc-btn primary" onclick="openReader('${esc(ch.sid)}','${esc(ch.next_key)}')">Next Chapter →</button>
    </div>
    <button class="pill" style="margin-top:6px" onclick="closeReader()">Back to Series</button>`;
}
async function maybeAppendNextEndlessChapter(vp,sc,sig){
  if(!isWebEndlessActive() || S.endlessLoading || !S.endlessChs.length) return;
  const last=S.endlessChs[S.endlessChs.length-1];
  if(!last.next_key) return;
  const remain=sc.scrollHeight-(vp.scrollTop+vp.clientHeight);
  if(remain>2500) return;
  S.endlessLoading=true;
  try{
    const res=await fetch(`/api/read/${esc(last.sid)}/${encodeURIComponent(last.next_key)}/info`);
    if(!res.ok || !isWebEndlessActive() || sig.aborted){S.endlessLoading=false;return;}
    const info=await res.json();
    const chIdx=S.endlessChs.length;
    const enc=encodeURIComponent(last.next_key);
    const sec=document.createElement('section');
    sec.className='endless-ch';
    sec.dataset.chIdx=String(chIdx);
    const divLbl=info.chapter_num||info.title||'Next';
    let html=`<div class="endless-div"><span>${esc(divLbl)}</span></div>`;
    for(let i=0;i<info.page_count;i++){
      const src=pageUrl(last.sid,enc,i);
      html+=`<img class="rscroll-img-pending" data-ch="${chIdx}" data-i="${i}" data-src="${src}" decoding="async">`;
    }
    sec.innerHTML=html;
    const eocEl=$('reoc')||sc.querySelector('.eoc');
    if(eocEl) sc.insertBefore(sec,eocEl);
    else sc.appendChild(sec);

    const newImgs=[...sec.querySelectorAll('img')];
    newImgs.forEach(img=>{
      const g=S.endlessGlobalImgs.length;
      img.dataset.g=String(g);
      S.endlessGlobalImgs.push(img);
      img.addEventListener('load',()=>{
        if(img.naturalWidth>0 && img.naturalHeight>0){
          img.style.aspectRatio=`${img.naturalWidth} / ${img.naturalHeight}`;
          img.classList.remove('rscroll-img-pending');
        }
      },{signal:sig});
      if(S.io) S.io.observe(img);
    });
    const newCh={sid:last.sid,key:last.next_key,...info,page:0,markedDone:false,collapsed:false,el:sec};
    S.endlessChs.push(newCh);
    if(info.next_key && eocEl){
      eocEl.style.display='none';
    } else if(eocEl){
      eocEl.innerHTML=buildEocInnerHtml(newCh,true);
      eocEl.style.display='';
    }
  }catch(_){}
  S.endlessLoading=false;
}
function bindEndlessScrollHandler(vp,sc,sig){
  scrollHandler=()=>{
    if(!S.reader || S.isZooming) return;
    const vpTop=vp.getBoundingClientRect().top;
    const probeY=vpTop+vp.clientHeight*0.35;
    const imgs=S.endlessGlobalImgs;
    let bestG=-1;
    for(let i=0;i<imgs.length;i++){
      const im=imgs[i];
      if(!im||!im.isConnected) continue;
      if(im.getBoundingClientRect().top<=probeY) bestG=i; else if(bestG>=0) break;
    }
    if(bestG>=0){
      const activeIm=imgs[bestG];
      const chIdx=Number(activeIm.dataset.ch||0);
      const pgIdx=Number(activeIm.dataset.i||0);
      const ch=S.endlessChs[chIdx];
      if(ch){
        if(chIdx!==S.endlessActiveChIdx){
          if(chIdx>S.endlessActiveChIdx && !S.reader.staleSync){
            for(let k=S.endlessActiveChIdx;k<chIdx;k++){
              const prevCh=S.endlessChs[k];
              if(prevCh && !prevCh.markedDone){
                prevCh.markedDone=true;
                fetch('/api/progress',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:prevCh.sid,ch_key:prevCh.key,page:Math.max(0,prevCh.page_count-1),total_pages:prevCh.page_count,completed:true,device:CLIENT_DEVICE,client_session_at:S.reader.sessionAt||0,session_id:CLIENT_SESSION_ID})})
                  .then(res=>res.ok?res.json():null)
                  .then(d=>{if(d&&d.series_updated_at&&S.reader)S.reader.sessionAt=Math.max(S.reader.sessionAt||0,d.series_updated_at);})
                  .catch(()=>{});
              }
            }
          }
          S.endlessActiveChIdx=chIdx;
          S.reader={...S.reader,key:ch.key,title:ch.title,chapter_num:ch.chapter_num,page_count:ch.page_count,prev_key:ch.prev_key,next_key:ch.next_key,is_mummified:ch.is_mummified,page:pgIdx};
          syncEndlessHudControls(ch);
          collapseOldEndlessChapters(chIdx);
        }
        if(pgIdx!==S.reader.page){
          S.reader.page=pgIdx;
          S.readingPage=pgIdx;
          scheduleProgress();
        }
      }
      warmEndlessWindow(bestG);
    }
    maybeAppendNextEndlessChapter(vp,sc,sig);
  };
  vp.addEventListener('scroll',scrollHandler,{passive:true,signal:sig});
}

function updatePageIndicators(p){
  const r=S.reader; if(!r) return;
  const lbl=$('rpage-lbl');
  if(lbl){
    if(isWebEndlessActive()){
      lbl.textContent=r.chapter_num||r.title;
    } else if(S.mode==='paged' && S.slots[S.slotIdx] && S.slots[S.slotIdx].pages.length>1){
      const ps=S.slots[S.slotIdx].pages;
      lbl.textContent=`${ps[0]+1}-${ps[ps.length-1]+1} / ${r.page_count}`;
    } else {
      lbl.textContent=`${p+1} / ${r.page_count}`;
    }
  }
  const scr=$('rscrub'); if(scr) scr.value=p;
}
function onScrubPage(val){
  if(!S.reader) return;
  const p=Math.max(0,Math.min(S.reader.page_count-1,Number(val)||0));
  if(S.mode==='paged'){
    goToSlot(findSlotForPage(p),false);
  } else {
    S.reader.page=p;
    S.readingPage=p;
    updatePageIndicators(p);
    warmScrollWindow(p);
    const vp=$('rsc-vp'), sc=$('rsc');
    if(vp&&sc){
      const t=sc.querySelector(`img[data-i="${p}"]`);
      if(t) vp.scrollTop=t.offsetTop;
    }
    scheduleProgress();
  }
}

/* =====================================================================
   Paged Mode: 3-Slot Sliding Track + Focal Pinch + Inertia + Edge Turn
   ===================================================================== */
function slotInnerHtml(slotIdx){
  if(!S.reader || slotIdx<0 || slotIdx>=S.slots.length) return '';
  const slot=S.slots[slotIdx];
  if(slot.spread){
    const cls=`rpaged-zoom spread ${S.dir==='rtl'?'rtl':''}`;
    if(slot.pages.length===2){
      return `<div class="${cls}"><img src="${readerPageUrl(S.reader,slot.pages[0])}" decoding="async"><img src="${readerPageUrl(S.reader,slot.pages[1])}" decoding="async"></div>`;
    }
    return `<div class="${cls}"><img src="${readerPageUrl(S.reader,slot.pages[0])}" decoding="async"><div class="blank-half"></div></div>`;
  }
  return `<div class="rpaged-zoom"><img src="${readerPageUrl(S.reader,slot.pages[0])}" decoding="async"></div>`;
}
function refreshPagedTrackDom(){
  const track=$('rpaged-track');
  if(!track) return;
  const prevIdx=S.dir==='rtl'?S.slotIdx+1:S.slotIdx-1;
  const nextIdx=S.dir==='rtl'?S.slotIdx-1:S.slotIdx+1;
  track.innerHTML=`<div class="rpaged-slot" id="rslot-l">${slotInnerHtml(prevIdx)}</div>
    <div class="rpaged-slot" id="rslot-c">${slotInnerHtml(S.slotIdx)}</div>
    <div class="rpaged-slot" id="rslot-r">${slotInnerHtml(nextIdx)}</div>`;
  track.classList.add('no-trans');
  track.style.transform='translate3d(-33.3333%,0,0)';
  void track.offsetWidth;
  track.classList.remove('no-trans');
}
function curZoomEl(){
  const c=$('rslot-c');
  return c?c.querySelector('.rpaged-zoom'):null;
}
function applyPzTransform(smooth){
  const z=curZoomEl(); if(!z) return;
  z.classList.toggle('no-trans',!smooth);
  z.style.transform=`translate3d(${S.pz.tx}px,${S.pz.ty}px,0) scale(${S.pz.scale})`;
}
function pagedZoomBounds(z){
  if(!z) return {maxX:0,maxY:0};
  const imgs=z.querySelectorAll('img');
  let bw=0, bh=0;
  if(imgs.length>0){
    imgs.forEach(im=>{const r=im.getBoundingClientRect(); bw+=r.width; bh=Math.max(bh,r.height);});
    // Use unscaled layout box so bounds never drift during zoom
    if(S.pz.scale>0){bw/=S.pz.scale; bh/=S.pz.scale;}
  } else {
    bw=window.innerWidth; bh=window.innerHeight;
  }
  const sw=window.innerWidth, sh=window.innerHeight;
  return {
    maxX:Math.max(0,(bw*S.pz.scale-sw)/2 + sw*0.06),
    maxY:Math.max(0,(bh*S.pz.scale-sh)/2 + sh*0.18)
  };
}
function updatePagedPan(newX,newY,allowRubber){
  const z=curZoomEl();
  if(!z) return {overX:0,overY:0};
  if(S.pz.scale<=1.01){
    S.pz.tx=0; S.pz.ty=0;
    applyPzTransform(false);
    return {overX:0,overY:0};
  }
  const {maxX,maxY}=pagedZoomBounds(z);
  const rb=0.15;
  let overX=0, overY=0;
  if(newX>maxX){overX=newX-maxX; S.pz.tx=allowRubber?maxX+overX*rb:maxX;}
  else if(newX<-maxX){overX=newX+maxX; S.pz.tx=allowRubber?-maxX+overX*rb:-maxX;}
  else {S.pz.tx=newX;}
  if(newY>maxY){overY=newY-maxY; S.pz.ty=allowRubber?maxY+overY*rb:maxY;}
  else if(newY<-maxY){overY=newY+maxY; S.pz.ty=allowRubber?-maxY+overY*rb:-maxY;}
  else {S.pz.ty=newY;}
  applyPzTransform(false);
  return {overX,overY};
}
function zoomPagedAt(targetScale,clientX,clientY,smooth){
  const next=Math.max(0.5,Math.min(4.0,targetScale));
  if(next<=1.01){
    S.pz.scale=next; S.pz.tx=0; S.pz.ty=0;
  } else {
    const cx=(clientX??window.innerWidth/2)-window.innerWidth/2;
    const cy=(clientY??window.innerHeight/2)-window.innerHeight/2;
    const ratio=next/(S.pz.scale||1);
    S.pz.tx=cx-(cx-S.pz.tx)*ratio;
    S.pz.ty=cy-(cy-S.pz.ty)*ratio;
    S.pz.scale=next;
    updatePagedPan(S.pz.tx,S.pz.ty,false);
  }
  applyPzTransform(!!smooth);
}
function zoomPagedBy(factor){
  stopPagedMomentum();
  zoomPagedAt(S.pz.scale*factor,window.innerWidth/2,window.innerHeight/2,true);
}
function resetPagedZoom(smooth){
  stopPagedMomentum();
  S.pz={scale:1,tx:0,ty:0};
  applyPzTransform(!!smooth);
}
function bounceBackPaged(ivx,ivy){
  stopPagedMomentum();
  const z=curZoomEl(); if(!z) return;
  let bvx=ivx*0.15, bvy=ivy*0.15;
  const step=()=>{
    if(!S.reader || S.mode!=='paged'){S.bounceId=0;return;}
    const {maxX,maxY}=pagedZoomBounds(z);
    const tx=Math.max(-maxX,Math.min(maxX,S.pz.tx));
    const ty=Math.max(-maxY,Math.min(maxY,S.pz.ty));
    const dx=tx-S.pz.tx, dy=ty-S.pz.ty;
    if(Math.abs(dx)<0.5&&Math.abs(dy)<0.5&&Math.abs(bvx)<0.5&&Math.abs(bvy)<0.5){
      S.pz.tx=tx; S.pz.ty=ty;
      applyPzTransform(false);
      S.bounceId=0; return;
    }
    bvx=bvx*0.8+dx*0.12;
    bvy=bvy*0.8+dy*0.12;
    S.pz.tx+=bvx; S.pz.ty+=bvy;
    applyPzTransform(false);
    S.bounceId=requestAnimationFrame(step);
  };
  S.bounceId=requestAnimationFrame(step);
}
function runPagedMomentum(vx0,vy0){
  stopPagedMomentum();
  const start=performance.now();
  const tau=325;
  const step=()=>{
    if(!S.reader || S.mode!=='paged'){S.momentumId=0;return;}
    const decay=Math.exp(-(performance.now()-start)/tau);
    const vx=vx0*decay, vy=vy0*decay;
    if(Math.hypot(vx,vy)<0.5){S.momentumId=0;return;}
    const res=updatePagedPan(S.pz.tx+vx,S.pz.ty+vy,true);
    if(res.overX!==0||res.overY!==0){
      S.momentumId=0;
      bounceBackPaged(vx,vy);
      return;
    }
    S.momentumId=requestAnimationFrame(step);
  };
  S.momentumId=requestAnimationFrame(step);
}

function updatePagedEoc(){
  const bar=$('rpaged-eoc');
  if(!bar||!S.reader) return;
  bar.style.display=(S.slotIdx>=S.slots.length-1)?'flex':'none';
}
function slotForDrag(dx){
  if(!dx) return null;
  const rtl=S.dir==='rtl';
  const step=dx<0?(rtl?-1:1):(rtl?1:-1);
  const t=S.slotIdx+step;
  if(t<0||t>=S.slots.length) return null;
  return t;
}
function goToSlot(nextIdx,animate){
  if(!S.reader||!S.slots.length) return;
  const clamped=Math.max(0,Math.min(S.slots.length-1,nextIdx));
  stopPagedMomentum();
  S.pz={scale:1,tx:0,ty:0};
  const track=$('rpaged-track');
  if(animate && track && clamped!==S.slotIdx){
    const movingRightSide=(S.dir==='rtl')?(clamped<S.slotIdx):(clamped>S.slotIdx);
    const targetPct=movingRightSide?'-66.6667%':'0%';
    track.classList.remove('no-trans');
    track.style.transform=`translate3d(${targetPct},0,0)`;
    let settled=false;
    const done=()=>{
      if(settled) return; settled=true;
      S.slotIdx=clamped;
      const slot=S.slots[S.slotIdx];
      S.readingPage=slot.pages[0];
      S.reader.page=S.readingPage;
      refreshPagedTrackDom();
      updatePageIndicators(S.readingPage);
      preloadPagedNeighbors(S.slotIdx);
      updatePagedEoc();
      scheduleProgress();
    };
    track.addEventListener('transitionend',done,{once:true});
    setTimeout(done,290);
    return;
  }
  S.slotIdx=clamped;
  const slot=S.slots[S.slotIdx];
  S.readingPage=slot.pages[0];
  S.reader.page=S.readingPage;
  refreshPagedTrackDom();
  updatePageIndicators(S.readingPage);
  preloadPagedNeighbors(S.slotIdx);
  updatePagedEoc();
  scheduleProgress();
}
function goNextSlot(){if(S.slotIdx<S.slots.length-1) goToSlot(S.slotIdx+1,true);}
function goPrevSlot(){if(S.slotIdx>0) goToSlot(S.slotIdx-1,true);}

function bindPagedGestures(stage,track,sig){
  const pDist=(a,b)=>Math.hypot(a.clientX-b.clientX,a.clientY-b.clientY);
  const pCenter=(a,b)=>({x:(a.clientX+b.clientX)/2,y:(a.clientY+b.clientY)/2});

  let gMode='';
  let pinchStartDist=0, pinchStartZoom=1, pinchCx=0, pinchCy=0, panBackupX=0, panBackupY=0;
  let panStartX=0, panStartY=0, panOffX=0, panOffY=0, edgeOverscroll=0;
  let dragStartX=0, dragStartY=0, dragCurX=0, dragStartTime=0, dragMoved=0;
  let lastMoveT=0, lastMoveX=0, lastMoveY=0, velHist=[];
  let lastTapT=0, lastTapX=0, lastTapY=0, tapTimer=null;

  const setTrackDrag=(dx)=>{
    const vw=window.innerWidth||1;
    const pct=-33.3333 + (dx/(vw*3))*100;
    track.classList.add('no-trans');
    track.style.transform=`translate3d(${pct}%,0,0)`;
  };
  const resetTrackPos=()=>{
    track.classList.remove('no-trans');
    track.style.transform='translate3d(-33.3333%,0,0)';
  };
  const pushVel=(x,y)=>{
    const now=Date.now(), dt=now-lastMoveT;
    if(dt>0 && dt<100){
      velHist.push({vx:(x-lastMoveX)/dt*16,vy:(y-lastMoveY)/dt*16,t:now});
      if(velHist.length>5) velHist.shift();
    }
    lastMoveT=now; lastMoveX=x; lastMoveY=y;
  };
  const avgVel=()=>{
    const now=Date.now();
    const rec=velHist.filter(v=>now-v.t<100);
    if(!rec.length) return {vx:0,vy:0};
    let svx=0,svy=0,ws=0;
    rec.forEach((v,i)=>{const w=Math.pow(2,i); svx+=v.vx*w; svy+=v.vy*w; ws+=w;});
    let vx=svx/ws, vy=svy/ws;
    if(Math.hypot(vx,vy)>2){vx*=1.2;vy*=1.2;}
    return {vx,vy};
  };

  stage.addEventListener('touchstart',e=>{
    if(e.target.closest('button,a,input')) return;
    S.lastTouchTs=Date.now();
    stopPagedMomentum();
    if(e.touches.length===2){
      e.preventDefault();
      clearTimeout(tapTimer);
      gMode='pinch';
      pinchStartDist=pDist(e.touches[0],e.touches[1])||1;
      pinchStartZoom=S.pz.scale;
      const c=pCenter(e.touches[0],e.touches[1]);
      pinchCx=c.x-window.innerWidth/2;
      pinchCy=c.y-window.innerHeight/2;
      panBackupX=S.pz.tx; panBackupY=S.pz.ty;
      resetTrackPos();
      return;
    }
    if(e.touches.length!==1) return;
    const t=e.touches[0];
    dragStartX=t.clientX; dragStartY=t.clientY; dragCurX=t.clientX;
    dragStartTime=Date.now(); dragMoved=0; edgeOverscroll=0;
    if(S.pz.scale>1.02){
      gMode='pan';
      panStartX=t.clientX; panStartY=t.clientY;
      panOffX=S.pz.tx; panOffY=S.pz.ty;
      lastMoveT=Date.now(); lastMoveX=t.clientX; lastMoveY=t.clientY; velHist=[];
    } else {
      gMode='drag';
    }
  },{passive:false,signal:sig});

  stage.addEventListener('touchmove',e=>{
    if(gMode==='pinch' && e.touches.length===2){
      e.preventDefault();
      const d=pDist(e.touches[0],e.touches[1]);
      const next=Math.max(0.5,Math.min(4.0,pinchStartZoom*(d/pinchStartDist)));
      if(next<=1.01){
        S.pz.scale=next; S.pz.tx=0; S.pz.ty=0;
      } else {
        const ratio=next/(pinchStartZoom||1);
        S.pz.scale=next;
        S.pz.tx=pinchCx-(pinchCx-panBackupX)*ratio;
        S.pz.ty=pinchCy-(pinchCy-panBackupY)*ratio;
      }
      applyPzTransform(false);
      return;
    }
    if(e.touches.length!==1) return;
    const t=e.touches[0];
    dragMoved=Math.max(dragMoved,Math.hypot(t.clientX-dragStartX,t.clientY-dragStartY));
    if(gMode==='pan'){
      e.preventDefault();
      pushVel(t.clientX,t.clientY);
      const dx=t.clientX-panStartX, dy=t.clientY-panStartY;
      const res=updatePagedPan(panOffX+dx,panOffY+dy,true);
      const horiz=Math.abs(dx)>Math.abs(dy)*1.5;
      if(res.overX!==0 && horiz){
        edgeOverscroll=res.overX;
        velHist=[];
        if(Math.abs(edgeOverscroll)>=10) setTrackDrag(edgeOverscroll*0.3);
      } else {
        edgeOverscroll=0;
        resetTrackPos();
      }
    } else if(gMode==='drag'){
      e.preventDefault();
      dragCurX=t.clientX;
      const dx=dragCurX-dragStartX;
      const atEdge=dx!==0 && slotForDrag(dx)===null;
      setTrackDrag(atEdge?dx*0.3:dx);
    }
  },{passive:false,signal:sig});

  stage.addEventListener('touchend',e=>{
    S.lastTouchTs=Date.now();
    if(gMode==='pinch'){
      if(e.touches.length<2){
        gMode='';
        if(S.pz.scale<1.08){resetPagedZoom(true);}
        else {updatePagedPan(S.pz.tx,S.pz.ty,false); applyPzTransform(true);}
      }
      return;
    }
    const t=e.changedTouches[0];
    if(dragMoved<12 && t){
      gMode='';
      resetTrackPos();
      const now=Date.now();
      if(now-lastTapT<290 && Math.hypot(t.clientX-lastTapX,t.clientY-lastTapY)<42){
        clearTimeout(tapTimer); lastTapT=0;
        if(S.pz.scale>1.05) resetPagedZoom(true);
        else zoomPagedAt(2.0,t.clientX,t.clientY,true);
      } else {
        lastTapT=now; lastTapX=t.clientX; lastTapY=t.clientY;
        tapTimer=setTimeout(()=>{
          if(S.pz.scale>1.05){toggleHud();return;}
          const fx=t.clientX/window.innerWidth;
          if(fx<0.25){S.dir==='rtl'?goNextSlot():goPrevSlot();}
          else if(fx>0.75){S.dir==='rtl'?goPrevSlot():goNextSlot();}
          else toggleHud();
        },260);
      }
      return;
    }
    if(gMode==='pan'){
      gMode='';
      if(Math.abs(edgeOverscroll)>120){
        const isNext=S.dir==='rtl'?(edgeOverscroll>0):(edgeOverscroll<0);
        edgeOverscroll=0;
        resetTrackPos();
        if(isNext) goNextSlot(); else goPrevSlot();
      } else {
        edgeOverscroll=0;
        resetTrackPos();
        const {vx,vy}=avgVel();
        const z=curZoomEl();
        if(z){
          const {maxX,maxY}=pagedZoomBounds(z);
          if(Math.abs(S.pz.tx)>maxX+0.5||Math.abs(S.pz.ty)>maxY+0.5){
            bounceBackPaged(vx,vy);
          } else if(Math.hypot(vx,vy)>=1){
            runPagedMomentum(vx,vy);
          } else {
            applyPzTransform(true);
          }
        }
      }
      return;
    }
    if(gMode==='drag'){
      gMode='';
      const dx=dragCurX-dragStartX;
      const elapsed=Date.now()-dragStartTime;
      const quick=elapsed<300 && Math.abs(dx)>30;
      const threshold=window.innerWidth*0.15;
      if(Math.abs(dx)>threshold||quick){
        const target=slotForDrag(dx);
        if(target!==null){goToSlot(target,true);return;}
      }
      resetTrackPos();
    }
  },{passive:true,signal:sig});

  /* Mouse drag / click / wheel / dblclick */
  let mMode='', mStartX=0, mStartY=0, mOffX=0, mOffY=0, mMoved=0, mWheelCool=0;
  stage.addEventListener('mousedown',e=>{
    if(e.button!==0 || e.target.closest('button,a,input')) return;
    stopPagedMomentum();
    mStartX=e.clientX; mStartY=e.clientY; mOffX=S.pz.tx; mOffY=S.pz.ty; mMoved=0;
    mMode=S.pz.scale>1.02?'pan':'drag';
  },{signal:sig});
  window.addEventListener('mousemove',e=>{
    if(!mMode) return;
    const dx=e.clientX-mStartX, dy=e.clientY-mStartY;
    mMoved=Math.max(mMoved,Math.hypot(dx,dy));
    if(mMode==='pan'){
      updatePagedPan(mOffX+dx,mOffY+dy,true);
    } else if(mMoved>4){
      const atEdge=dx!==0 && slotForDrag(dx)===null;
      setTrackDrag(atEdge?dx*0.3:dx);
    }
  },{signal:sig});
  window.addEventListener('mouseup',e=>{
    if(!mMode) return;
    const was=mMode; mMode='';
    if(mMoved<8){
      resetTrackPos();
      if(S.pz.scale>1.05){return;}
      const fx=e.clientX/window.innerWidth;
      if(fx<0.25){S.dir==='rtl'?goNextSlot():goPrevSlot();}
      else if(fx>0.75){S.dir==='rtl'?goPrevSlot():goNextSlot();}
      else toggleHud();
      return;
    }
    if(was==='pan'){
      const z=curZoomEl();
      if(z){
        const {maxX,maxY}=pagedZoomBounds(z);
        if(Math.abs(S.pz.tx)>maxX+0.5||Math.abs(S.pz.ty)>maxY+0.5) bounceBackPaged(0,0);
        else applyPzTransform(true);
      }
    } else {
      const dx=e.clientX-mStartX;
      if(Math.abs(dx)>window.innerWidth*0.15){
        const target=slotForDrag(dx);
        if(target!==null){goToSlot(target,true);return;}
      }
      resetTrackPos();
    }
  },{signal:sig});
  stage.addEventListener('dblclick',e=>{
    if(Date.now()-S.lastTouchTs<500 || e.target.closest('button,a,input')) return;
    if(S.pz.scale>1.05) resetPagedZoom(true);
    else zoomPagedAt(2.0,e.clientX,e.clientY,true);
  },{signal:sig});
  stage.addEventListener('wheel',e=>{
    if(e.ctrlKey||e.metaKey){
      e.preventDefault();
      zoomPagedAt(S.pz.scale*(e.deltaY<0?1.18:1/1.18),e.clientX,e.clientY,false);
      return;
    }
    if(S.pz.scale>1.05) return;
    const primary=Math.abs(e.deltaX)>Math.abs(e.deltaY)?e.deltaX:e.deltaY;
    if(Math.abs(primary)<8) return;
    e.preventDefault();
    const now=Date.now();
    if(now<mWheelCool) return;
    mWheelCool=now+170;
    if(primary>0) goNextSlot(); else goPrevSlot();
  },{passive:false,signal:sig});
}

/* Scroll Mode: two-phase GPU pinch + aspect-ratio zero-squish + smooth double-tap */
function bindScrollGestures(vp,sc,r,sig){
  let pMode='', pStartD=0, pStartZ=1, pStartCx=0, pStartCy=0, pLastCx=0, pLastCy=0;
  let pSnap=null, pRatio=1, pRaf=0;
  let tx=0, ty=0, moved=false, lastTapT=0, lastTapX=0, lastTapY=0, tapTimer=null;
  const pDist=(a,b)=>Math.hypot(a.clientX-b.clientX,a.clientY-b.clientY);
  const pMid=(a,b)=>({x:(a.clientX+b.clientX)/2,y:(a.clientY+b.clientY)/2});

  const paintPinch=()=>{
    pRaf=0;
    if(!pSnap) return;
    const vw=vp.clientWidth||window.innerWidth;
    const projW=pSnap.startW*pRatio;
    let dx=pLastCx-pStartCx;
    const dy=pLastCy-pStartCy;
    if(projW<=vw+2) dx=0;
    sc.style.transform=`translate3d(${dx}px,${dy}px,0) scale(${pRatio})`;
  };

  vp.addEventListener('touchstart',e=>{
    if(e.target.closest('button,a,input')) return;
    S.lastTouchTs=Date.now();
    if(e.touches.length===2){
      e.preventDefault();
      pMode='pinch'; moved=true; clearTimeout(tapTimer);
      pStartD=pDist(e.touches[0],e.touches[1])||1;
      pStartZ=S.scrollZoom;
      const m=pMid(e.touches[0],e.touches[1]);
      pStartCx=m.x; pStartCy=m.y; pLastCx=m.x; pLastCy=m.y;
      pSnap=snapshotScrollAnchor(vp,sc,m.x,m.y);
      pRatio=1;
      S.isZooming=true;
      sc.style.transition='none';
      sc.style.willChange='transform';
      sc.style.transformOrigin=`${pSnap.docX}px ${pSnap.docY}px`;
      sc.style.transform='translate3d(0,0,0) scale(1)';
    } else if(e.touches.length===1){
      pMode='one'; tx=e.touches[0].clientX; ty=e.touches[0].clientY; moved=false;
    }
  },{passive:false,signal:sig});

  vp.addEventListener('touchmove',e=>{
    if(pMode==='pinch' && e.touches.length===2 && pSnap){
      e.preventDefault();
      const d=pDist(e.touches[0],e.touches[1]);
      const m=pMid(e.touches[0],e.touches[1]);
      pLastCx=m.x; pLastCy=m.y;
      const rawZ=pStartZ*(d/pStartD);
      const clampedZ=Math.max(0.45,Math.min(3.0,rawZ));
      pRatio=clampedZ/Math.max(0.01,pStartZ);
      if(!pRaf) pRaf=requestAnimationFrame(paintPinch);
    } else if(pMode==='one' && e.touches.length===1){
      if(Math.hypot(e.touches[0].clientX-tx,e.touches[0].clientY-ty)>10) moved=true;
    }
  },{passive:false,signal:sig});

  vp.addEventListener('touchend',e=>{
    S.lastTouchTs=Date.now();
    if(pMode==='pinch'){
      if(e.touches.length<2){
        if(pRaf){cancelAnimationFrame(pRaf);pRaf=0;}
        pMode='';
        let finalZ=pStartZ*pRatio;
        if(finalZ>0.94 && finalZ<1.06) finalZ=1.0;
        const snap=pSnap; pSnap=null;
        if(snap){
          commitScrollWidth(finalZ,snap.anchorImg,snap.fracY,snap.docX,snap.startW,pLastCx,pLastCy);
        } else {
          S.isZooming=false;
        }
      }
      return;
    }
    if(moved||e.target.closest('button,a,input')) return;
    const t=e.changedTouches[0];
    if(!t) return;
    const now=Date.now();
    if(now-lastTapT<280 && Math.hypot(t.clientX-lastTapX,t.clientY-lastTapY)<40){
      clearTimeout(tapTimer); lastTapT=0;
      toggleScrollDoubleTap(t.clientX,t.clientY);
    } else {
      lastTapT=now; lastTapX=t.clientX; lastTapY=t.clientY;
      tapTimer=setTimeout(()=>toggleHud(),240);
    }
    moved=false;
  },{passive:true,signal:sig});

  vp.addEventListener('wheel',e=>{
    if(!e.ctrlKey && !e.metaKey) return;
    e.preventDefault();
    const snap=snapshotScrollAnchor(vp,sc,e.clientX,e.clientY);
    commitScrollWidth(S.scrollZoom*(e.deltaY<0?1.15:1/1.15),snap.anchorImg,snap.fracY,snap.docX,snap.startW,e.clientX,e.clientY);
  },{passive:false,signal:sig});

  sc.addEventListener('dblclick',e=>{
    if(Date.now()-S.lastTouchTs<500 || e.target.closest('button,a,input')) return;
    clearTimeout(tapTimer);
    toggleScrollDoubleTap(e.clientX,e.clientY);
  },{signal:sig});

  scrollHandler=()=>{
    if(!S.reader || S.isZooming) return;
    const mid=vp.scrollTop+vp.clientHeight*0.35;
    const children=sc.querySelectorAll('img');
    let best=r.page;
    for(let i=0;i<children.length;i++){
      if(children[i].offsetTop<=mid) best=i; else break;
    }
    if(best!==r.page){r.page=best;S.readingPage=best;updatePageIndicators(best);warmScrollWindow(best);scheduleProgress();}
  };
  vp.addEventListener('scroll',scrollHandler,{passive:true,signal:sig});
}

if(window.visualViewport){
  const pinHud=()=>{
    if(!S.reader) return;
    const vv=window.visualViewport;
    const root=document.documentElement;
    root.style.setProperty('--vv-top',Math.max(0,vv.offsetTop)+'px');
    root.style.setProperty('--vv-bot',Math.max(0,window.innerHeight-(vv.offsetTop+vv.height))+'px');
  };
  window.visualViewport.addEventListener('resize',pinHud);
  window.visualViewport.addEventListener('scroll',pinHud);
}

function renderReader(){
  teardownReaderListeners();
  releaseReaderImages();
  const r=S.reader; if(!r) return;
  const ac=new AbortController();
  S.readerAC=ac;
  const sig=ac.signal;
  const root=$('reader-root');

  // Block iOS/iPadOS Safari native page pinch while reader is open
  ['gesturestart','gesturechange','gestureend'].forEach(ev=>{
    root.addEventListener(ev,e=>e.preventDefault(),{passive:false,signal:sig});
  });

  window.addEventListener('keydown',e=>{
    if(!S.reader) return;
    if(e.key==='Escape'){
      if(S.mode==='paged' && S.pz.scale>1.05) resetPagedZoom(true);
      else closeReader();
    } else if(S.mode==='paged'){
      if(e.key==='ArrowRight'){e.preventDefault(); S.dir==='rtl'?goPrevSlot():goNextSlot();}
      else if(e.key==='ArrowLeft'){e.preventDefault(); S.dir==='rtl'?goNextSlot():goPrevSlot();}
      else if(e.key===' '||e.key==='PageDown'||e.key==='ArrowDown'){e.preventDefault(); goNextSlot();}
      else if(e.key==='PageUp'||e.key==='ArrowUp'){e.preventDefault(); goPrevSlot();}
      else if(e.key==='Home'){e.preventDefault(); goToSlot(0,true);}
      else if(e.key==='End'){e.preventDefault(); goToSlot(S.slots.length-1,true);}
      else if(e.key==='+'||e.key==='='){zoomPagedBy(1.25);}
      else if(e.key==='-'){zoomPagedBy(1/1.25);}
      else if(e.key==='0'){resetPagedZoom(true);}
    }
  },{signal:sig});

  const enc=encodeURIComponent(r.key);
  const endlessOn=isWebEndlessActive();
  const dlHref=r.isMummified?`/api/mummified/${encodeURIComponent(r.mumId)}/download`:`/api/download/${esc(r.sid)}/${enc}`;
  const top=`<div id="rhud-top" class="rhud-top ${S.hud?'':'hide'}">
    <div class="rhud-top-row">
      <button class="rbtn" onclick="closeReader()">‹ Back</button>
      <div class="rhud-title">${esc(r.title)}</div>
      <div class="rhud-btns">
        <button class="rbtn" onclick="toggleMode()">${S.mode==='scroll'?'Paged':'Scroll'}</button>
        ${S.mode==='paged'?`<button class="rbtn" onclick="toggleDirection()">${S.dir.toUpperCase()}</button>`:''}
        ${S.mode==='paged'?`<button class="rbtn" onclick="toggleSpread()">${S.spreadPref==='single'?'1P':S.spreadPref==='spread'?'2P':'Auto'}</button>`:''}
        <button class="rbtn" onclick="openReaderSettings()" title="Settings">⚙</button>
        <a class="rbtn" href="${dlHref}" download title="Download">↓</a>
      </div>
    </div>
  </div>`;
  const midExtra=S.mode==='scroll'
    ? `<button class="rbtn" id="fit-btn" onclick="cycleFit()">${S.hFit?'Fit W':S.fitMode==='fit'?'Fit':S.fitMode==='wide'?'Wide':'Full'}</button>`
    : `<div style="display:flex;gap:4px"><button class="rbtn" onclick="zoomPagedBy(1/1.25)">−</button><button class="rbtn" onclick="resetPagedZoom(true)">1×</button><button class="rbtn" onclick="zoomPagedBy(1.25)">+</button></div>`;
  const bot=endlessOn
    ? `<div id="rhud-bot" class="rhud-bot ${S.hud?'':'hide'}">
        <div class="rhud-bot-row">
          <button id="rend-prev" class="rbtn" ${r.prev_key?`onclick="openReader('${esc(r.sid)}','${esc(r.prev_key)}')"`:'disabled'}>Prev</button>
          <span id="rpage-lbl" class="rhud-page-lbl">${esc(r.chapter_num||r.title)}</span>
          <div class="rhud-btns">
            ${midExtra}
            <button id="rend-next" class="rbtn" ${r.next_key?`onclick="openReader('${esc(r.sid)}','${esc(r.next_key)}')"`:'disabled'}>Next</button>
          </div>
        </div>
      </div>`
    : `<div id="rhud-bot" class="rhud-bot ${S.hud?'':'hide'}">
        <input id="rscrub" class="rscrub ${S.mode==='paged'&&S.dir==='rtl'?'rtl':''}" type="range" min="0" max="${Math.max(0,r.page_count-1)}" value="${r.page}" oninput="onScrubPage(this.value)">
        <div class="rhud-bot-row">
          <button class="rbtn" ${r.prev_key?`onclick="openReader('${esc(r.sid)}','${esc(r.prev_key)}')"`:'disabled'}>Prev</button>
          <span id="rpage-lbl" class="rhud-page-lbl">${r.page+1} / ${r.page_count}</span>
          <div class="rhud-btns">
            ${midExtra}
            <button class="rbtn" ${r.next_key?`onclick="openReader('${esc(r.sid)}','${esc(r.next_key)}')"`:'disabled'}>Next</button>
          </div>
        </div>
      </div>`;

  if(S.mode==='scroll'){
    let imgs='';
    for(let i=0;i<r.page_count;i++){
      const src=readerPageUrl(r,i);
      const eager=(i>=r.page-3 && i<=r.page+6);
      imgs+=`<img class="rscroll-img-pending" data-ch="0" data-g="${i}" data-i="${i}" data-src="${src}" decoding="async" ${eager?`src="${src}"`:''}>`;
    }
    const eoc=`<div class="eoc" id="reoc" ${endlessOn&&r.next_key?'style="display:none"':''}>${buildEocInnerHtml(r,endlessOn)}</div>`;
    const bodyInner=endlessOn
      ? `<section class="endless-ch" data-ch-idx="0">${imgs}</section>${eoc}`
      : `${imgs}${eoc}`;
    root.innerHTML=`${top}<div class="rscroll-vp ${endlessOn?'endless':''}" id="rsc-vp"><div class="rscroll-doc" id="rsc">${bodyInner}</div></div>${bot}`;
    const vp=$('rsc-vp');
    const sc=$('rsc');
    sc.style.width=scrollBaseWidth(vp)+'px';

    const lockAspect=img=>{
      if(img.naturalWidth>0 && img.naturalHeight>0){
        img.style.aspectRatio=`${img.naturalWidth} / ${img.naturalHeight}`;
        img.classList.remove('rscroll-img-pending');
      }
    };
    sc.querySelectorAll('img').forEach(img=>{
      img.addEventListener('load',()=>lockAspect(img),{signal:sig});
      if(img.complete && img.naturalWidth>0) lockAspect(img);
    });

    if('IntersectionObserver' in window){
      S.io=new IntersectionObserver(entries=>{
        if(S.isZooming) return;
        for(const en of entries){
          const img=en.target;
          const idx=Number(img.dataset.i||0);
          if(en.isIntersecting){
            if(!img.getAttribute('src') && img.dataset.src){img.setAttribute('src',img.dataset.src);}
          } else if(!endlessOn && img.getAttribute('src') && Math.abs(idx-r.page)>12){
            img.src='';
            img.removeAttribute('src');
          }
        }
      },{root:vp,rootMargin:'6000px 0px'});
      sc.querySelectorAll('img').forEach(img=>S.io.observe(img));
    }
    bindScrollGestures(vp,sc,r,sig);
    if(endlessOn){
      S.endlessChs=[{...r,markedDone:false,collapsed:false,el:sc.querySelector('section.endless-ch')}];
      S.endlessGlobalImgs=[...sc.querySelectorAll('img')];
      S.endlessActiveChIdx=0;
      S.endlessLoading=false;
      if(scrollHandler){vp.removeEventListener('scroll',scrollHandler);}
      bindEndlessScrollHandler(vp,sc,sig);
      warmEndlessWindow(r.page);
      setTimeout(()=>maybeAppendNextEndlessChapter(vp,sc,sig),300);
    } else {
      warmScrollWindow(r.page);
    }

    window.addEventListener('resize',()=>{
      if(!S.reader || S.mode!=='scroll' || S.isZooming) return;
      const vw=vp.clientWidth||window.innerWidth;
      const nextW=Math.max(180,Math.round(scrollBaseWidth(vp)*S.scrollZoom));
      sc.style.width=nextW+'px';
      vp.style.overflowX=(nextW>vw+2)?'auto':'hidden';
    },{signal:sig});

    if(r.page>0){
      setTimeout(()=>{const t=sc.querySelector(`img[data-i="${r.page}"]`);if(t)vp.scrollTop=t.offsetTop;},140);
    } else {
      vp.scrollTop=0;
    }
  } else {
    S.slots=buildSlots(r.page_count);
    S.slotIdx=findSlotForPage(S.readingPage);
    const eocBar=`<div class="rpaged-eoc" id="rpaged-eoc" style="display:${S.slotIdx>=S.slots.length-1?'flex':'none'}">
      <button class="rbtn" ${r.prev_key?`onclick="openReader('${esc(r.sid)}','${esc(r.prev_key)}')"`:'disabled'}>← Previous</button>
      ${r.next_key
        ? `<button class="rbtn" style="background:var(--accent)" onclick="openReader('${esc(r.sid)}','${esc(r.next_key)}')">Next Chapter →</button>`
        : `<button class="rbtn" style="background:var(--accent)" onclick="closeReader()">The End · Back</button>`}
    </div>`;
    root.innerHTML=`${top}<div class="rpaged-root" id="rpaged-root"><div class="rpaged-track" id="rpaged-track"></div></div>${eocBar}${bot}`;
    refreshPagedTrackDom();
    updatePageIndicators(S.readingPage);
    preloadPagedNeighbors(S.slotIdx);
    bindPagedGestures($('rpaged-root'),$('rpaged-track'),sig);

    window.addEventListener('resize',()=>{
      if(!S.reader || S.mode!=='paged') return;
      if(S.spreadPref==='auto'){
        S.slots=buildSlots(S.reader.page_count);
        S.slotIdx=findSlotForPage(S.readingPage);
        refreshPagedTrackDom();
        updatePageIndicators(S.readingPage);
        preloadPagedNeighbors(S.slotIdx);
      }
    },{signal:sig});
  }
  if(r.staleSync){
    showReaderSyncBanner('stale',r.staleSync);
  } else if(r.isPeekAhead && r.frontier_chapter_num){
    showReaderSyncBanner('peek',r.frontier_chapter_num);
  }
}

/* Zero-pressure background sync across devices (polls tiny 24-byte /api/sync-version) */
async function checkSyncVersion(){
  if(document.hidden || S.reader) return;
  try{
    const r=await fetch('/api/sync-version');
    const d=await r.json();
    if(d && d.v && S.syncVer && d.v!==S.syncVer){
      await refreshHome();
      if(S.tab==='series'&&S.series) await openSeries(S.series.id,'',true,true);
      else {
        if(S.tab==='history') await fetchHistory(true);
        if(S.tab==='archive') await fetchMummified();
        render();
      }
    }
  }catch(_){}
}
setInterval(checkSyncVersion,15000);
document.addEventListener('visibilitychange',()=>{
  if(!document.hidden){
    if(S.reader) checkReaderCrossDeviceSync();
    else checkSyncVersion();
  }
});
window.addEventListener('focus',()=>{
  if(S.reader) checkReaderCrossDeviceSync();
});

document.querySelectorAll('#sec-switch button').forEach(b=>b.classList.toggle('active',b.dataset.sec===S.sec));
go('home',true);
</script>
</body>
</html>
"##;
