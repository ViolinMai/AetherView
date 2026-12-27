pub const INDEX_HTML: &str = r##"<!DOCTYPE html>
<html lang="en" dir="ltr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=5,user-scalable=yes,viewport-fit=cover">
<meta name="apple-mobile-web-app-capable" content="yes">
<meta name="apple-mobile-web-app-status-bar-style" content="black">
<title>AetherView Manga</title>
<style>
:root{--bg:#000;--card:#1c1c1e;--hover:#2c2c2e;--sel:#3a3a3c;--text:#fff;--muted:#8e8e93;--accent:#0a84ff;--green:#30d158;--orange:#ff9f0a;--r:12px}
*{box-sizing:border-box;-webkit-tap-highlight-color:transparent}
html,body{margin:0;padding:0;background:var(--bg);color:var(--text);font-family:-apple-system,BlinkMacSystemFont,"SF Pro Display","Segoe UI",Roboto,sans-serif;min-height:100vh;direction:ltr}
a{color:inherit;text-decoration:none}
button{font:inherit;color:inherit;background:none;border:0;cursor:pointer}
.app{display:flex;min-height:100vh}
.side{width:232px;flex-shrink:0;padding:20px 14px;border-right:1px solid #1c1c1e;position:sticky;top:0;height:100vh;display:flex;flex-direction:column;gap:18px}
.brand{font-size:24px;font-weight:700;padding:0 8px;letter-spacing:-.02em}
.group{background:var(--card);border-radius:var(--r);padding:4px;display:flex;flex-direction:column;gap:2px}
.nav{display:flex;align-items:center;gap:10px;padding:10px 12px;border-radius:9px;font-size:14px;font-weight:500;text-align:left;width:100%}
.nav:hover{background:var(--hover)}
.nav.active{background:var(--sel);font-weight:600}
.main{flex:1;padding:24px 32px 64px;max-width:1400px;width:100%;min-width:0}
h1{font-size:32px;font-weight:700;margin:0 0 22px;letter-spacing:-.02em;direction:ltr;unicode-bidi:isolate;text-align:left}
h2{font-size:21px;font-weight:700;margin:0 0 14px;letter-spacing:-.01em;direction:ltr;text-align:left}
.sec{margin-bottom:34px}
.sec-head{display:flex;align-items:center;justify-content:space-between;margin-bottom:14px}
.sec-head h2{margin:0}
.link{color:var(--accent);font-size:13px;font-weight:500}
.hrow{display:flex;flex-wrap:wrap;gap:18px}
.hcard-wrap{display:flex;align-items:center;gap:4px;width:348px;max-width:100%;padding:4px 6px 4px 4px;border-radius:var(--r);transition:background .15s}
.hcard-wrap:hover{background:rgba(255,255,255,.065)}
.hcard{display:flex;align-items:center;gap:14px;flex:1;min-width:0;padding:2px;text-align:left}
.hthumb{width:76px;height:110px;border-radius:9px;object-fit:cover;background:var(--card);flex-shrink:0}
.hmeta{min-width:0;flex:1;display:flex;flex-direction:column;gap:4px}
.htitle{font-size:15px;font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;direction:ltr;unicode-bidi:isolate;text-align:left}
.hsub{font-size:13px;color:var(--muted);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;direction:ltr;unicode-bidi:isolate;text-align:left}
.haccent{font-size:12px;font-weight:500;color:var(--accent);text-align:left}
.hdone{font-size:12px;font-weight:500;color:var(--green)}
.nbadge{display:inline-block;align-self:flex-start;background:var(--accent);color:#fff;font-size:10px;font-weight:700;padding:2px 7px;border-radius:5px}
.bar{height:3px;border-radius:2px;background:rgba(255,255,255,.14);overflow:hidden;margin-top:2px}
.bar>i{display:block;height:100%;background:var(--accent);border-radius:2px}
.pgrid{display:grid;grid-template-columns:repeat(auto-fill,minmax(168px,1fr));gap:22px}
.pcard{display:flex;flex-direction:column;gap:6px;text-align:left;padding:6px;border-radius:var(--r);transition:background .15s;position:relative}
.pcard:hover{background:rgba(255,255,255,.065)}
.pcard.selected{background:rgba(10,132,255,.22);outline:1.5px solid var(--accent)}
.pcover-wrap{position:relative;aspect-ratio:1/1.4;border-radius:10px;overflow:hidden;background:var(--card)}
.pcover{width:100%;height:100%;object-fit:cover;display:block}
.pcover.dim{opacity:.48}
.chk{position:absolute;right:8px;bottom:8px;width:24px;height:24px;border-radius:50%;background:var(--green);color:#000;font-weight:700;font-size:13px;display:flex;align-items:center;justify-content:center}
.seldot{position:absolute;left:8px;bottom:8px;width:22px;height:22px;border-radius:50%;border:1.5px solid rgba(255,255,255,.72);background:rgba(0,0,0,.45);display:flex;align-items:center;justify-content:center;color:#fff;font-size:12px;font-weight:700}
.seldot.on{background:var(--accent);border-color:#fff}
.cbadge{position:absolute;left:8px;top:8px;background:var(--accent);color:#fff;font-size:10px;font-weight:700;padding:2px 6px;border-radius:5px}
.star{position:absolute;right:8px;top:8px;background:rgba(0,0,0,.65);color:#ffd60a;width:22px;height:22px;border-radius:50%;display:flex;align-items:center;justify-content:center;font-size:12px}
.pbar{position:absolute;left:8px;right:8px;bottom:8px;height:3px;border-radius:2px;background:rgba(0,0,0,.55);overflow:hidden}
.pbar>i{display:block;height:100%;background:var(--accent)}
.ptitle{font-size:14px;font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;direction:ltr;unicode-bidi:isolate;text-align:left}
.pmeta{font-size:12px;color:var(--muted);display:flex;align-items:center;justify-content:space-between;gap:6px;min-height:24px;direction:ltr;unicode-bidi:isolate}
.more{width:30px;height:28px;border-radius:7px;display:flex;align-items:center;justify-content:center;color:var(--muted);font-size:17px;font-weight:700;flex-shrink:0}
.more:hover{background:var(--hover);color:var(--text)}
.search-in{width:100%;max-width:460px;background:var(--card);color:var(--text);border:0;border-radius:10px;padding:11px 14px;font-size:15px;outline:none;margin-bottom:20px}
.head-bar{display:flex;align-items:center;gap:10px;flex-wrap:wrap;margin-bottom:18px}
.head-bar h1{margin:0;flex:1;min-width:160px}
.pill{background:var(--card);padding:8px 14px;border-radius:9px;font-size:13px;font-weight:500;color:var(--text)}
.pill:hover{background:var(--hover)}
.pill.acc{color:var(--accent)}
.pill.on{background:var(--sel)}
.back{width:34px;height:34px;border-radius:9px;display:flex;align-items:center;justify-content:center;font-size:18px;background:var(--card)}
.back:hover{background:var(--hover)}
.hist-row{display:flex;align-items:center;gap:14px;padding:8px;border-radius:var(--r);width:100%;text-align:left}
.hist-row:hover{background:rgba(255,255,255,.06)}
.hist-thumb{width:54px;height:78px;border-radius:8px;object-fit:cover;background:var(--card);flex-shrink:0}
.tag-del{font-size:11px;color:var(--orange);background:rgba(255,159,10,.16);padding:3px 8px;border-radius:6px;font-weight:600;flex-shrink:0}
.empty{background:var(--card);border-radius:var(--r);padding:42px 24px;text-align:center;color:var(--muted);font-size:14px}
/* Modal / Action Sheet */
.backdrop{position:fixed;inset:0;background:rgba(0,0,0,.68);z-index:120;display:flex;align-items:center;justify-content:center;padding:16px}
.sheet{background:#1c1c1e;border-radius:16px;width:100%;max-width:380px;padding:16px;display:flex;flex-direction:column;gap:8px;box-shadow:0 16px 48px rgba(0,0,0,.7)}
.sheet-title{font-size:16px;font-weight:700;padding:4px 8px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;direction:ltr;unicode-bidi:isolate;text-align:left}
.sheet-sub{font-size:12px;color:var(--muted);padding:0 8px 6px;text-align:left}
.sheet-btn{width:100%;text-align:left;padding:12px 14px;border-radius:10px;background:#2c2c2e;font-size:14px;font-weight:500;display:flex;align-items:center;justify-content:space-between;gap:8px}
.sheet-btn:hover{background:#3a3a3c}
.sheet-btn.danger{color:#ff6961}
.sheet-btn.acc{color:var(--accent)}
/* Reader HUD — smooth gradient dimming scrims, zero solid bar boxes */
.rhud-top,.rhud-bot{position:fixed;left:0;right:0;z-index:90;display:flex;align-items:center;justify-content:space-between;gap:10px;transition:transform .2s ease,opacity .2s ease;pointer-events:auto}
.rhud-top{top:0;padding:calc(env(safe-area-inset-top,0px) + 10px) 16px 28px;background:linear-gradient(to bottom,rgba(0,0,0,.85),rgba(0,0,0,.45) 58%,rgba(0,0,0,0))}
.rhud-bot{bottom:0;padding:28px 16px calc(env(safe-area-inset-bottom,0px) + 12px);background:linear-gradient(to top,rgba(0,0,0,.85),rgba(0,0,0,.45) 58%,rgba(0,0,0,0))}
.rhud-top.hide{transform:translateY(-100%);opacity:0;pointer-events:none}
.rhud-bot.hide{transform:translateY(100%);opacity:0;pointer-events:none}
.rbtn{background:rgba(255,255,255,.12);color:#fff;padding:7px 12px;border-radius:9px;font-size:13px;font-weight:500;backdrop-filter:blur(8px)}
.rbtn:hover{background:rgba(255,255,255,.22)}
.rbtn:disabled{opacity:.35}
/* Scroll Mode — native document flow gives 100% fluid pinch-to-zoom, 2D pan & inertial scroll on iOS/iPadOS/Android */
.rscroll-doc{width:100%;min-height:100vh;background:#000;padding:0;margin:0}
.rscroll-doc img{display:block;width:100%;max-width:960px;height:auto;margin:0 auto;background:#09090a;user-select:none;-webkit-user-drag:none}
.rscroll-doc.wide img{max-width:1280px}
.rscroll-doc.full img{max-width:none}
/* Paged Mode — full touch/finger interactive zoom, bounded 2D pan, swipe page turn & double-tap zoom */
.rpaged{position:fixed;inset:0;z-index:70;background:#000;overflow:hidden;touch-action:none;display:flex;align-items:center;justify-content:center;user-select:none}
.rpaged img{max-width:100vw;max-height:100vh;width:auto;height:auto;object-fit:contain;display:block;transform-origin:center center;will-change:transform;-webkit-user-drag:none;pointer-events:none}
@media(max-width:760px){
  .app{flex-direction:column}
  .side{width:100%;height:auto;position:sticky;top:0;z-index:20;flex-direction:row;align-items:center;padding:10px 12px;background:rgba(0,0,0,.92);backdrop-filter:blur(12px);border-right:0;border-bottom:1px solid #1c1c1e;gap:10px}
  .brand{font-size:17px;padding:0 4px}
  .group{flex-direction:row;overflow-x:auto;flex:1;padding:3px}
  .nav{padding:7px 11px;font-size:12px;white-space:nowrap;width:auto}
  .main{padding:18px 14px 48px}
  h1{font-size:26px}
  .hcard-wrap{width:100%}
  .pgrid{grid-template-columns:repeat(auto-fill,minmax(126px,1fr));gap:14px}
}
</style>
</head>
<body>
<div class="app" id="app-shell">
  <aside class="side">
    <div class="brand">Manga</div>
    <nav class="group">
      <button class="nav active" data-tab="home" onclick="go('home')">Reading Now</button>
      <button class="nav" data-tab="favorites" onclick="go('favorites')">Favorites</button>
      <button class="nav" data-tab="all" onclick="go('all')">All Manga</button>
      <button class="nav" data-tab="search" onclick="go('search')">Search</button>
      <button class="nav" data-tab="history" onclick="go('history')">History</button>
    </nav>
  </aside>
  <main class="main" id="view"><div class="empty">Loading library…</div></main>
</div>
<div id="reader-root"></div>
<div id="modal-root"></div>
<script>
const S={
  tab:'home', home:null, series:null, q:'', hq:'',
  reader:null,
  mode:localStorage.getItem('av_mode')||'scroll',
  fitMode:localStorage.getItem('av_fit')||'fit',
  hud:true, navSeq:0, selMode:false, selKeys:new Set(),
  savedScrollY:0,
  pz:{scale:1,tx:0,ty:0}
};
const $=id=>document.getElementById(id);
const esc=s=>String(s??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const fmtSz=b=>!b?'':b>=1073741824?(b/1073741824).toFixed(2)+' GB':b>=1048576?(b/1048576).toFixed(1)+' MB':Math.round(b/1024)+' KB';

function applyAccent(hex){if(hex)document.documentElement.style.setProperty('--accent',hex);}
function setActiveNav(tab){document.querySelectorAll('.nav').forEach(b=>b.classList.toggle('active',b.dataset.tab===tab));}
async function go(tab){
  const seq=++S.navSeq;
  S.tab=tab; S.series=null; S.selMode=false; S.selKeys.clear();
  setActiveNav(tab);
  if(S.home) render();
  try{
    const r=await fetch('/api/home');
    if(seq!==S.navSeq) return;
    S.home=await r.json();
    applyAccent(S.home.accent_hex);
    if(S.tab===tab) render();
  }catch(_){}
}
async function refreshHome(){
  try{
    const r=await fetch('/api/home');
    S.home=await r.json();
    applyAccent(S.home.accent_hex);
  }catch(_){}
}
async function openSeries(id){
  const seq=++S.navSeq;
  S.tab='series'; S.selMode=false; S.selKeys.clear(); setActiveNav('all');
  const r=await fetch('/api/series/'+encodeURIComponent(id));
  if(seq!==S.navSeq) return;
  S.series=await r.json();
  render();
  window.scrollTo(0,0);
}
function render(){
  const v=$('view');
  if(!S.home){v.innerHTML='<div class="empty">Loading…</div>';return;}
  if(S.tab==='home'){
    let h='<h1>Reading Now</h1>';
    if((S.home.reading_now||[]).length){
      h+='<div class="sec"><h2>Pick Up Where You Left Off</h2><div class="hrow">';
      for(const it of S.home.reading_now){
        const pct=it.total_pages?Math.round(((it.page+1)/it.total_pages)*100):0;
        h+=`<div class="hcard-wrap">
          <button class="hcard" onclick="openReader('${esc(it.series_id)}','${esc(it.chapter_key)}')">
            <img class="hthumb" loading="lazy" src="/api/chapter-cover/${esc(it.series_id)}/${encodeURIComponent(it.chapter_key)}">
            <div class="hmeta"><div class="htitle">${esc(it.chapter_title)}</div><div class="hsub">${esc(it.series_name)}</div>
            <div class="hsub">${esc(it.when)}</div><div class="haccent">${pct}% · P.${it.page+1}${it.total_pages?'/'+it.total_pages:''}</div>
            <div class="bar"><i style="width:${pct}%"></i></div></div>
          </button>
          <button class="more" onclick="event.stopPropagation();openChapterMenu('${esc(it.series_id)}','${esc(it.chapter_key)}','${esc(it.chapter_title)}',0,0)">⋯</button>
        </div>`;
      }
      h+='</div></div>';
    }
    if((S.home.next_up||[]).length){
      h+='<div class="sec"><h2>Next Up</h2><div class="hrow">';
      for(const it of S.home.next_up){
        h+=`<div class="hcard-wrap">
          <button class="hcard" onclick="openReader('${esc(it.series_id)}','${esc(it.chapter_key)}')">
            <img class="hthumb" loading="lazy" src="/api/chapter-cover/${esc(it.series_id)}/${encodeURIComponent(it.chapter_key)}">
            <div class="hmeta"><div class="htitle">${esc(it.chapter_title)}</div><div class="hsub">${esc(it.series_name)}</div>
            <div class="hsub">After ${esc(it.last_finished_title)}</div><div class="haccent">Next Chapter</div></div>
          </button>
          <button class="more" onclick="event.stopPropagation();openChapterMenu('${esc(it.series_id)}','${esc(it.chapter_key)}','${esc(it.chapter_title)}',0,0)">⋯</button>
        </div>`;
      }
      h+='</div></div>';
    }
    if((S.home.new_chapters||[]).length){
      h+='<div class="sec"><div class="sec-head"><h2>New Chapters</h2><span class="link">Last 7 days</span></div><div class="hrow">';
      for(const nb of S.home.new_chapters){
        h+=`<div class="hcard-wrap">
          <button class="hcard" onclick="openSeries('${esc(nb.series_id)}')">
            <img class="hthumb" loading="lazy" src="/api/chapter-cover/${esc(nb.series_id)}/${encodeURIComponent(nb.latest_key)}">
            <div class="hmeta"><span class="nbadge">${esc(nb.badge)}</span><div class="htitle">${esc(nb.headline)}</div>
            <div class="hsub">${esc(nb.series_name)}</div><div class="hsub">${esc(nb.when)}</div></div>
          </button>
          <button class="more" onclick="event.stopPropagation();openSeriesMenu('${esc(nb.series_id)}','${esc(nb.series_name)}',0)">⋯</button>
        </div>`;
      }
      h+='</div></div>';
    }
    h+='<div class="sec"><div class="sec-head"><h2>Your Manga</h2><button class="link" onclick="go(\'all\')">See All</button></div>';
    h+=renderSeriesGrid(S.home.series||[]);
    h+='</div>';
    v.innerHTML=h;
  } else if(S.tab==='favorites'){
    const favS=(S.home.series||[]).filter(s=>s.is_favorite);
    const favC=(S.home.favorite_chapters||[]);
    let h='<h1>Favorites</h1>';
    if(!favS.length && !favC.length){h+='<div class="empty">No favorites yet. Tap ⋯ on any manga or chapter to add it.</div>';}
    if(favS.length){h+=`<div class="sec"><h2>Series</h2>${renderSeriesGrid(favS)}</div>`;}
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
    v.innerHTML=h;
  } else if(S.tab==='all'){
    v.innerHTML=`<h1>All Manga</h1>${renderSeriesGrid(S.home.series||[])}`;
  } else if(S.tab==='search'){
    const ql=S.q.trim().toLowerCase();
    const list=(S.home.series||[]).filter(s=>!ql||s.name.toLowerCase().includes(ql));
    v.innerHTML=`<h1>Search</h1><input id="sin" class="search-in" placeholder="Search manga series…" value="${esc(S.q)}" oninput="S.q=this.value;renderSearchResults()"><div id="sres">${renderSeriesGrid(list)}</div>`;
    const inp=$('sin'); if(inp){inp.focus();inp.setSelectionRange(inp.value.length,inp.value.length);}
  } else if(S.tab==='history'){
    v.innerHTML=`<h1>History</h1><input id="hin" class="search-in" placeholder="Search history…" value="${esc(S.hq)}" oninput="S.hq=this.value;renderHistoryList()"><div id="hlist">${buildHistoryHtml()}</div>`;
  } else if(S.tab==='series' && S.series){
    const s=S.series;
    let h=`<div class="head-bar"><button class="back" onclick="go('home')">‹</button><h1>${esc(s.name)}</h1>`;
    if(S.selMode){
      h+=`<button class="pill" onclick="selAll()">All</button>
          <button class="pill acc" onclick="bulkMark(true)">Read (${S.selKeys.size})</button>
          <button class="pill" onclick="bulkMark(false)">Unread</button>
          <button class="pill on" onclick="S.selMode=false;S.selKeys.clear();render()">Done</button>`;
    } else {
      if(s.resume_key) h+=`<button class="pill acc" onclick="openReader('${esc(s.id)}','${esc(s.resume_key)}')">Resume</button>`;
      h+=`<button class="pill" onclick="S.selMode=true;S.selKeys.clear();render()">Select</button>`;
      h+=`<button class="pill" onclick="openDownloadSheet('${esc(s.id)}','${esc(s.name)}')">Download</button>`;
      h+=`<button class="pill" onclick="openSeriesMenu('${esc(s.id)}','${esc(s.name)}',${s.is_favorite?1:0})">⋯</button>`;
    }
    h+=`</div><div class="hsub" style="margin-bottom:18px">${s.completed_count}/${s.total_chapters} read</div><div class="pgrid">`;
    for(const ch of s.chapters){
      const cov=`/api/chapter-cover/${esc(s.id)}/${encodeURIComponent(ch.key)}`;
      const isSel=S.selKeys.has(ch.key);
      const badge=ch.completed?'<div class="chk">✓</div>':(ch.progress>0?`<div class="pbar"><i style="width:${Math.round(ch.progress*100)}%"></i></div>`:'');
      const selDot=S.selMode?`<div class="seldot ${isSel?'on':''}">${isSel?'✓':''}</div>`:'';
      const newB=(ch.is_new&&!ch.completed)?'<div class="cbadge">NEW</div>':'';
      const starB=ch.is_favorite?'<div class="star">★</div>':'';
      const sub=[ch.chapter_badge,fmtSz(ch.size_bytes),ch.pages?ch.pages+'p':''].filter(Boolean).join(' · ')||(ch.completed?'Read':'');
      const tapAction=S.selMode
        ? `toggleSel('${esc(ch.key)}')`
        : `openReader('${esc(s.id)}','${esc(ch.key)}')`;
      h+=`<div class="pcard ${isSel?'selected':''}">
        <button style="text-align:left;width:100%" onclick="${tapAction}">
          <div class="pcover-wrap"><img class="pcover ${ch.completed?'dim':''}" loading="lazy" src="${cov}">${newB}${starB}${badge}${selDot}</div>
          <div class="ptitle" style="margin-top:8px">${esc(ch.title)}</div>
        </button>
        <div class="pmeta"><span>${esc(sub)}</span><button class="more" onclick="openChapterMenu('${esc(s.id)}','${esc(ch.key)}','${esc(ch.title)}',${ch.completed?1:0},${ch.is_favorite?1:0})">⋯</button></div>
      </div>`;
    }
    h+='</div>';
    v.innerHTML=h;
  }
}
function renderSearchResults(){
  const ql=S.q.trim().toLowerCase();
  const list=(S.home.series||[]).filter(s=>!ql||s.name.toLowerCase().includes(ql));
  const el=$('sres'); if(el) el.innerHTML=renderSeriesGrid(list);
}
function buildHistoryHtml(){
  const ql=S.hq.trim().toLowerCase();
  const list=(S.home.history||[]).filter(it=>!ql||it.chapter_title.toLowerCase().includes(ql)||it.folder_name.toLowerCase().includes(ql));
  if(!list.length) return '<div class="empty">No matching history.</div>';
  return list.map(it=>{
    const cov=it.thumb_file
      ? `/api/history-thumb/${encodeURIComponent(it.thumb_file)}`
      : (it.series_id?`/api/chapter-cover/${esc(it.series_id)}/${encodeURIComponent(it.chapter_key)}`:'');
    const img=cov?`<img class="hist-thumb" loading="lazy" src="${cov}" onerror="this.style.visibility='hidden'">`:`<div class="hist-thumb"></div>`;
    const badge=it.chapter_badge?it.chapter_badge+' · ':'';
    const st=it.completed
      ? `<span class="hdone">${esc(badge)}Read</span>`
      : `<span class="haccent">${esc(badge)}${it.total_pages?Math.round(((it.page+1)/it.total_pages)*100)+'% · ':''}P.${it.page+1}</span>`;
    const click=it.exists&&it.series_id?`onclick="openReader('${esc(it.series_id)}','${esc(it.chapter_key)}')"`:'';
    const del=it.exists?'':'<span class="tag-del">Deleted</span>';
    return `<button class="hist-row" ${click}>${img}<div class="hmeta"><div class="htitle">${esc(it.chapter_title)}</div><div class="hsub">${esc(it.folder_name)}</div><div class="hsub">${esc(it.when)}</div></div>${st}${del}</button>`;
  }).join('');
}
function renderHistoryList(){const el=$('hlist');if(el)el.innerHTML=buildHistoryHtml();}
function renderSeriesGrid(list){
  if(!list.length) return '<div class="empty">No manga found.</div>';
  return '<div class="pgrid">'+list.map(s=>`<div class="pcard">
    <button style="text-align:left;width:100%" onclick="openSeries('${esc(s.id)}')">
      <div class="pcover-wrap"><img class="pcover" loading="lazy" src="/api/cover/${esc(s.id)}">${s.is_favorite?'<div class="star">★</div>':''}</div>
      <div class="ptitle" style="margin-top:8px">${esc(s.name)}</div>
    </button>
    <div class="pmeta"><span>${s.completed_count}/${s.total_chapters} read</span><button class="more" onclick="openSeriesMenu('${esc(s.id)}','${esc(s.name)}',${s.is_favorite?1:0})">⋯</button></div>
  </div>`).join('')+'</div>';
}

/* Selection */
function toggleSel(k){if(S.selKeys.has(k))S.selKeys.delete(k);else S.selKeys.add(k);render();}
function selAll(){if(!S.series)return;S.series.chapters.forEach(c=>S.selKeys.add(c.key));render();}
async function bulkMark(completed){
  if(!S.series||!S.selKeys.size) return;
  await fetch('/api/mark-read',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:S.series.id,ch_keys:[...S.selKeys],completed})});
  S.selMode=false; S.selKeys.clear();
  await refreshHome();
  await openSeries(S.series.id);
}

/* Modals / Action Sheets */
function closeModal(){$('modal-root').innerHTML='';}
function openSeriesMenu(sid,name,isFav){
  $('modal-root').innerHTML=`<div class="backdrop" onclick="if(event.target===this)closeModal()"><div class="sheet">
    <div class="sheet-title">${esc(name)}</div>
    <div class="sheet-sub">Manga Series</div>
    <button class="sheet-btn" onclick="toggleFav('${esc(sid)}','')">${isFav?'Remove from Favorites':'Add to Favorites'}<span>★</span></button>
    <button class="sheet-btn acc" onclick="openDownloadSheet('${esc(sid)}','${esc(name)}')">Download Series (iPad / iOS)<span>↓</span></button>
    <button class="sheet-btn danger" onclick="hideItem('${esc(sid)}','')">Hide Series<span>✕</span></button>
    <button class="sheet-btn" onclick="closeModal()">Cancel</button>
  </div></div>`;
}
function openChapterMenu(sid,ckey,title,isDone,isFav){
  $('modal-root').innerHTML=`<div class="backdrop" onclick="if(event.target===this)closeModal()"><div class="sheet">
    <div class="sheet-title">${esc(title)}</div>
    <div class="sheet-sub">Chapter</div>
    <button class="sheet-btn" onclick="markOne('${esc(sid)}','${esc(ckey)}',${isDone?0:1})">${isDone?'Mark as Unread':'Mark as Read'}<span>✓</span></button>
    <button class="sheet-btn" onclick="toggleFav('${esc(sid)}','${esc(ckey)}')">${isFav?'Remove from Favorites':'Add to Favorites'}<span>★</span></button>
    <a class="sheet-btn acc" href="/api/download/${esc(sid)}/${encodeURIComponent(ckey)}" download onclick="closeModal()">Download Chapter<span>↓</span></a>
    <button class="sheet-btn" onclick="hideItem('${esc(sid)}','${esc(ckey)}')">Hide Chapter<span>◌</span></button>
    <button class="sheet-btn danger" onclick="deleteChapter('${esc(sid)}','${esc(ckey)}','${esc(title)}')">Delete Chapter<span>🗑</span></button>
    <button class="sheet-btn" onclick="closeModal()">Cancel</button>
  </div></div>`;
}
async function markOne(sid,ckey,done){
  closeModal();
  await fetch('/api/mark-read',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:sid,ch_keys:[ckey],completed:!!done})});
  await refreshHome();
  if(S.tab==='series'&&S.series) await openSeries(S.series.id); else render();
}
async function toggleFav(sid,ckey){
  closeModal();
  await fetch('/api/favorite',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:sid,ch_key:ckey||null})});
  await refreshHome();
  if(S.tab==='series'&&S.series) await openSeries(S.series.id); else render();
}
async function hideItem(sid,ckey){
  closeModal();
  await fetch('/api/hide',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:sid,ch_key:ckey||null,hidden:true})});
  await refreshHome();
  if(ckey&&S.tab==='series'&&S.series) await openSeries(S.series.id); else go('home');
}
async function deleteChapter(sid,ckey,title){
  if(!confirm(`Move "${title}" to Trash?`)) return;
  closeModal();
  await fetch('/api/delete',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:sid,ch_key:ckey})});
  await refreshHome();
  if(S.tab==='series'&&S.series) await openSeries(S.series.id); else render();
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

/* Native Touch/Finger Manga Reader (Strict LTR) */
let progTimer=null, scrollHandler=null;
function sendProgress(beacon){
  if(!S.reader) return;
  const r=S.reader;
  const done=r.page_count>0 && r.page>=r.page_count-1;
  const body=JSON.stringify({series_id:r.sid,ch_key:r.key,page:r.page,total_pages:r.page_count,completed:done});
  if(beacon && navigator.sendBeacon){
    navigator.sendBeacon('/api/progress',new Blob([body],{type:'application/json'}));
  } else {
    fetch('/api/progress',{method:'POST',headers:{'Content-Type':'application/json'},body});
  }
}
function scheduleProgress(){clearTimeout(progTimer);progTimer=setTimeout(()=>sendProgress(false),600);}
window.addEventListener('beforeunload',()=>sendProgress(true));

async function openReader(sid,key){
  const res=await fetch(`/api/read/${esc(sid)}/${encodeURIComponent(key)}/info`);
  if(!res.ok) return;
  const info=await res.json();
  if(!S.reader) S.savedScrollY=window.scrollY;
  S.reader={sid,key,...info,page:info.page||0};
  S.hud=true;
  S.pz={scale:1,tx:0,ty:0};
  $('app-shell').style.display='none';
  renderReader();
}
function detachScrollHandler(){
  if(scrollHandler){window.removeEventListener('scroll',scrollHandler);scrollHandler=null;}
}
function closeReader(){
  detachScrollHandler();
  sendProgress(true);
  S.reader=null;
  $('reader-root').innerHTML='';
  $('app-shell').style.display='';
  window.scrollTo(0,S.savedScrollY||0);
  refreshHome().then(()=>{if(S.series)openSeries(S.series.id);else render();});
}
function toggleHud(){S.hud=!S.hud;document.querySelectorAll('.rhud-top,.rhud-bot').forEach(el=>el.classList.toggle('hide',!S.hud));}
function toggleMode(){S.mode=S.mode==='scroll'?'paged':'scroll';localStorage.setItem('av_mode',S.mode);S.pz={scale:1,tx:0,ty:0};renderReader();}
function cycleFit(){
  S.fitMode=S.fitMode==='fit'?'wide':S.fitMode==='wide'?'full':'fit';
  localStorage.setItem('av_fit',S.fitMode);
  const el=$('rsc');
  if(el){el.classList.toggle('wide',S.fitMode==='wide');el.classList.toggle('full',S.fitMode==='full');}
  const btn=$('fit-btn');
  if(btn) btn.textContent=S.fitMode==='fit'?'Fit':S.fitMode==='wide'?'Wide':'Full';
}
function setPage(p){
  if(!S.reader) return;
  p=Math.max(0,Math.min(S.reader.page_count-1,p));
  S.reader.page=p;
  S.pz={scale:1,tx:0,ty:0};
  const lbl=$('rpage-lbl'); if(lbl) lbl.textContent=`${p+1} / ${S.reader.page_count}`;
  const img=$('rpaged-img');
  if(img){
    img.style.transition='none';
    img.src=`/api/read/${esc(S.reader.sid)}/${encodeURIComponent(S.reader.key)}/page/${p}`;
    applyPzTransform(img);
  }
  scheduleProgress();
}

/* Bounded 2D Pan + Pinch-to-Zoom helpers for Paged Mode */
function clampPz(img){
  const vw=window.innerWidth, vh=window.innerHeight;
  const rectScale=S.pz.scale;
  const bw=img.offsetWidth||vw, bh=img.offsetHeight||vh;
  const maxX=Math.max(0,(bw*rectScale-vw)/2);
  const maxY=Math.max(0,(bh*rectScale-vh)/2);
  S.pz.tx=Math.max(-maxX,Math.min(maxX,S.pz.tx));
  S.pz.ty=Math.max(-maxY,Math.min(maxY,S.pz.ty));
  if(rectScale<=1.01){S.pz.tx=0;S.pz.ty=0;}
}
function applyPzTransform(img,smooth){
  if(!img) return;
  img.style.transition=smooth?'transform .2s cubic-bezier(.2,.8,.2,1)':'none';
  img.style.transform=`translate3d(${S.pz.tx}px,${S.pz.ty}px,0) scale(${S.pz.scale})`;
}
function zoomPagedBy(factor){
  const img=$('rpaged-img'); if(!img) return;
  S.pz.scale=Math.max(1,Math.min(4.5,S.pz.scale*factor));
  clampPz(img);
  applyPzTransform(img,true);
}
function bindPagedGestures(stage,img){
  let lastTapT=0, lastTapX=0, lastTapY=0, tapTimer=null;
  let mode='', startX=0, startY=0, startTx=0, startTy=0, startDist=0, startScale=1, swipeDx=0;
  const dist=(a,b)=>Math.hypot(a.clientX-b.clientX,a.clientY-b.clientY);

  stage.addEventListener('touchstart',e=>{
    if(e.touches.length===2){
      mode='pinch';
      clearTimeout(tapTimer);
      startDist=dist(e.touches[0],e.touches[1])||1;
      startScale=S.pz.scale;
      startX=(e.touches[0].clientX+e.touches[1].clientX)/2;
      startY=(e.touches[0].clientY+e.touches[1].clientY)/2;
      startTx=S.pz.tx; startTy=S.pz.ty;
    } else if(e.touches.length===1){
      mode='one';
      startX=e.touches[0].clientX; startY=e.touches[0].clientY;
      startTx=S.pz.tx; startTy=S.pz.ty; swipeDx=0;
    }
  },{passive:true});

  stage.addEventListener('touchmove',e=>{
    if(mode==='pinch' && e.touches.length===2){
      e.preventDefault();
      const d=dist(e.touches[0],e.touches[1]);
      const cx=(e.touches[0].clientX+e.touches[1].clientX)/2;
      const cy=(e.touches[0].clientY+e.touches[1].clientY)/2;
      const next=Math.max(1,Math.min(4.5,startScale*(d/startDist)));
      const ratio=next/startScale;
      const mx=cx-window.innerWidth/2, my=cy-window.innerHeight/2;
      S.pz.scale=next;
      S.pz.tx=startTx*ratio+(mx-mx*ratio)+(cx-startX);
      S.pz.ty=startTy*ratio+(my-my*ratio)+(cy-startY);
      clampPz(img); applyPzTransform(img,false);
    } else if(mode==='one' && e.touches.length===1){
      const dx=e.touches[0].clientX-startX, dy=e.touches[0].clientY-startY;
      if(S.pz.scale>1.02){
        e.preventDefault();
        S.pz.tx=startTx+dx; S.pz.ty=startTy+dy;
        clampPz(img); applyPzTransform(img,false);
      } else {
        e.preventDefault();
        swipeDx=dx;
        img.style.transition='none';
        img.style.transform=`translate3d(${dx*0.65}px,0,0) scale(1)`;
      }
    }
  },{passive:false});

  stage.addEventListener('touchend',e=>{
    if(mode==='pinch'){
      if(e.touches.length<2){
        mode='';
        if(S.pz.scale<1.05){S.pz.scale=1;S.pz.tx=0;S.pz.ty=0;}
        clampPz(img); applyPzTransform(img,true);
      }
      return;
    }
    if(mode==='one'){
      mode='';
      const t=e.changedTouches[0];
      const dx=t.clientX-startX, dy=t.clientY-startY;
      const moved=Math.hypot(dx,dy);
      if(moved<12){
        const now=Date.now();
        if(now-lastTapT<280 && Math.hypot(t.clientX-lastTapX,t.clientY-lastTapY)<28){
          clearTimeout(tapTimer); lastTapT=0;
          if(S.pz.scale>1.15){S.pz.scale=1;S.pz.tx=0;S.pz.ty=0;}
          else{
            const mx=t.clientX-window.innerWidth/2, my=t.clientY-window.innerHeight/2;
            S.pz.scale=2.2; S.pz.tx=-mx*1.2; S.pz.ty=-my*1.2; clampPz(img);
          }
          applyPzTransform(img,true);
        } else {
          lastTapT=now; lastTapX=t.clientX; lastTapY=t.clientY;
          tapTimer=setTimeout(()=>{
            const x=t.clientX/window.innerWidth;
            if(x<0.25) setPage(S.reader.page-1);
            else if(x>0.75) setPage(S.reader.page+1);
            else toggleHud();
          },260);
        }
      } else if(S.pz.scale<=1.02){
        if(swipeDx<-55 && S.reader.page<S.reader.page_count-1) setPage(S.reader.page+1);
        else if(swipeDx>55 && S.reader.page>0) setPage(S.reader.page-1);
        else applyPzTransform(img,true);
      }
    }
  },{passive:true});

  // Desktop mouse wheel zoom & drag-pan
  let mDrag=false, mx0=0, my0=0, mtx0=0, mty0=0, mMoved=0;
  stage.addEventListener('wheel',e=>{
    if(!e.ctrlKey && !e.metaKey && S.pz.scale<=1.01) return;
    e.preventDefault();
    zoomPagedBy(e.deltaY<0?1.18:1/1.18);
  },{passive:false});
  stage.addEventListener('mousedown',e=>{
    if(e.button!==0) return;
    mDrag=true; mMoved=0; mx0=e.clientX; my0=e.clientY; mtx0=S.pz.tx; mty0=S.pz.ty;
  });
  window.addEventListener('mousemove',e=>{
    if(!mDrag || S.pz.scale<=1.02) return;
    const dx=e.clientX-mx0, dy=e.clientY-my0;
    mMoved=Math.hypot(dx,dy);
    S.pz.tx=mtx0+dx; S.pz.ty=mty0+dy;
    clampPz(img); applyPzTransform(img,false);
  });
  window.addEventListener('mouseup',e=>{
    if(!mDrag) return;
    mDrag=false;
    if(mMoved<8 && e.target===stage){
      const x=e.clientX/window.innerWidth;
      if(x<0.25) setPage(S.reader.page-1);
      else if(x>0.75) setPage(S.reader.page+1);
      else toggleHud();
    }
  });
  stage.addEventListener('dblclick',e=>{
    if(S.pz.scale>1.15){S.pz.scale=1;S.pz.tx=0;S.pz.ty=0;}
    else{
      const mx=e.clientX-window.innerWidth/2, my=e.clientY-window.innerHeight/2;
      S.pz.scale=2.2; S.pz.tx=-mx*1.2; S.pz.ty=-my*1.2; clampPz(img);
    }
    applyPzTransform(img,true);
  });
}

window.addEventListener('keydown',e=>{
  if(!S.reader) return;
  if(e.key==='Escape') closeReader();
  else if(S.mode==='paged'){
    if(e.key==='ArrowRight') setPage(S.reader.page+1);
    else if(e.key==='ArrowLeft') setPage(S.reader.page-1);
    else if(e.key==='+'||e.key==='=') zoomPagedBy(1.2);
    else if(e.key==='-') zoomPagedBy(1/1.2);
  }
});

function renderReader(){
  detachScrollHandler();
  const r=S.reader; if(!r) return;
  const enc=encodeURIComponent(r.key);
  const top=`<div class="rhud-top ${S.hud?'':'hide'}">
    <button class="rbtn" onclick="closeReader()">‹ Back</button>
    <div style="font-weight:600;font-size:14px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;direction:ltr;unicode-bidi:isolate">${esc(r.title)}</div>
    <div style="display:flex;gap:6px">
      <button class="rbtn" onclick="toggleMode()">${S.mode==='scroll'?'Paged':'Scroll'}</button>
      <a class="rbtn" href="/api/download/${esc(r.sid)}/${enc}" download>↓</a>
    </div>
  </div>`;
  const midExtra=S.mode==='scroll'
    ? `<button class="rbtn" id="fit-btn" onclick="cycleFit()">${S.fitMode==='fit'?'Fit':S.fitMode==='wide'?'Wide':'Full'}</button>`
    : `<div style="display:flex;gap:4px"><button class="rbtn" onclick="zoomPagedBy(1/1.25)">−</button><button class="rbtn" onclick="zoomPagedBy(1.25)">+</button></div>`;
  const bot=`<div class="rhud-bot ${S.hud?'':'hide'}">
    <button class="rbtn" ${r.prev_key?`onclick="openReader('${esc(r.sid)}','${esc(r.prev_key)}')"`:'disabled'}>Prev</button>
    <span id="rpage-lbl" style="font-size:13px;color:rgba(255,255,255,.85)">${r.page+1} / ${r.page_count}</span>
    ${midExtra}
    <button class="rbtn" ${r.next_key?`onclick="openReader('${esc(r.sid)}','${esc(r.next_key)}')"`:'disabled'}>Next</button>
  </div>`;

  if(S.mode==='scroll'){
    let imgs='';
    for(let i=0;i<r.page_count;i++){
      imgs+=`<img loading="lazy" data-i="${i}" src="/api/read/${esc(r.sid)}/${enc}/page/${i}">`;
    }
    const cls=S.fitMode==='wide'?'rscroll-doc wide':S.fitMode==='full'?'rscroll-doc full':'rscroll-doc';
    $('reader-root').innerHTML=`${top}<div class="${cls}" id="rsc">${imgs}</div>${bot}`;
    const sc=$('rsc');
    let tx=0,ty=0,moved=false;
    sc.addEventListener('touchstart',e=>{if(e.touches.length===1){tx=e.touches[0].clientX;ty=e.touches[0].clientY;moved=false;}else{moved=true;}},{passive:true});
    sc.addEventListener('touchmove',e=>{if(e.touches.length>1||Math.hypot(e.touches[0].clientX-tx,e.touches[0].clientY-ty)>10)moved=true;},{passive:true});
    sc.addEventListener('click',()=>{if(!moved)toggleHud();moved=false;});
    scrollHandler=()=>{
      if(!S.reader) return;
      const mid=window.scrollY+window.innerHeight*0.35;
      const children=sc.querySelectorAll('img');
      let best=r.page;
      for(let i=0;i<children.length;i++){
        if(children[i].offsetTop<=mid) best=i; else break;
      }
      if(best!==r.page){r.page=best;const lbl=$('rpage-lbl');if(lbl)lbl.textContent=`${best+1} / ${r.page_count}`;scheduleProgress();}
    };
    window.addEventListener('scroll',scrollHandler,{passive:true});
    if(r.page>0){
      setTimeout(()=>{const t=sc.querySelector(`img[data-i="${r.page}"]`);if(t)t.scrollIntoView();},140);
    } else {
      window.scrollTo(0,0);
    }
  } else {
    const src=`/api/read/${esc(r.sid)}/${enc}/page/${r.page}`;
    $('reader-root').innerHTML=`${top}<div class="rpaged" id="rpaged"><img id="rpaged-img" src="${src}"></div>${bot}`;
    bindPagedGestures($('rpaged'),$('rpaged-img'));
  }
}
go('home');
</script>
</body>
</html>
"##;
