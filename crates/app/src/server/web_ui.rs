pub const INDEX_HTML: &str = r##"<!DOCTYPE html>
<html lang="en" dir="ltr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1,user-scalable=no,viewport-fit=cover">
<meta name="apple-mobile-web-app-capable" content="yes">
<meta name="apple-mobile-web-app-status-bar-style" content="black">
<title>AetherView Reader</title>
<style>
:root{--bg:#000;--side:#18181b;--card:#242428;--hover:#303034;--sel:#404046;--text:#fff;--muted:#94949a;--accent:#0a84ff;--green:#30d158;--orange:#ff9f0a;--r:12px}
*{box-sizing:border-box;-webkit-tap-highlight-color:transparent}
html,body{margin:0;padding:0;background:var(--bg);color:var(--text);font-family:-apple-system,BlinkMacSystemFont,"SF Pro Display","Segoe UI",Roboto,sans-serif;min-height:100vh;direction:ltr;overflow-x:hidden}
a{color:inherit;text-decoration:none}
button{font:inherit;color:inherit;background:none;border:0;cursor:pointer}
.app{display:flex;min-height:100vh}
.side{width:248px;flex-shrink:0;padding:20px 14px;background:var(--side);border-right:1px solid #2c2c30;position:sticky;top:0;height:100vh;display:flex;flex-direction:column;gap:14px;z-index:25}
.brand{font-size:26px;font-weight:700;padding:0 8px;letter-spacing:-.02em}
.sec-switch{display:flex;gap:4px;background:var(--card);border-radius:var(--r);padding:4px}
.sec-switch button{flex:1;padding:7px 8px;border-radius:8px;font-size:13px;font-weight:600;color:var(--muted)}
.sec-switch button.active{background:var(--sel);color:var(--text)}
.group{background:var(--card);border-radius:var(--r);padding:4px;display:flex;flex-direction:column;gap:2px}
.nav{display:flex;align-items:center;justify-content:space-between;gap:10px;padding:11px 13px;border-radius:9px;font-size:15px;font-weight:500;text-align:left;width:100%}
.nav:hover{background:var(--hover)}
.nav.active{background:var(--sel);font-weight:600}
.nav-cnt{font-size:12px;color:var(--muted)}
.main-wrap{flex:1;position:relative;min-width:0;overflow:hidden;background:var(--bg)}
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
.head-bar{display:flex;align-items:center;gap:10px;flex-wrap:wrap;margin-bottom:18px}
.head-bar h1{margin:0;flex:1;min-width:160px}
.pill{background:#1c1c1e;padding:9px 15px;border-radius:9px;font-size:13px;font-weight:500;color:var(--text)}
.pill:hover{background:var(--hover)}
.pill.acc{color:var(--accent)}
.pill.on{background:var(--sel)}
.back{width:36px;height:36px;border-radius:9px;display:flex;align-items:center;justify-content:center;font-size:20px;background:#1c1c1e}
.back:hover{background:var(--hover)}
.hist-row{display:flex;align-items:center;gap:14px;padding:8px;border-radius:var(--r);width:100%;text-align:left}
.hist-row:hover{background:rgba(255,255,255,.065)}
.hist-thumb{width:60px;height:86px;border-radius:8px;object-fit:cover;background:#1c1c1e;flex-shrink:0}
.tag-del{font-size:11px;color:var(--orange);background:rgba(255,159,10,.16);padding:3px 8px;border-radius:6px;font-weight:600;flex-shrink:0}
.empty{background:#1c1c1e;border-radius:var(--r);padding:44px 24px;text-align:center;color:var(--muted);font-size:15px}
/* Modal / Action Sheet */
.backdrop{position:fixed;inset:0;background:rgba(0,0,0,.72);z-index:120;display:flex;align-items:center;justify-content:center;padding:16px}
.sheet{background:#1e1e22;border-radius:16px;width:100%;max-width:380px;padding:16px;display:flex;flex-direction:column;gap:8px;box-shadow:0 16px 48px rgba(0,0,0,.75)}
.sheet-title{font-size:16px;font-weight:700;padding:4px 8px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;direction:ltr;unicode-bidi:isolate;text-align:left}
.sheet-sub{font-size:12px;color:var(--muted);padding:0 8px 6px;text-align:left}
.sheet-btn{width:100%;text-align:left;padding:12px 14px;border-radius:10px;background:#2c2c30;font-size:14px;font-weight:500;display:flex;align-items:center;justify-content:space-between;gap:8px}
.sheet-btn:hover{background:#3a3a40}
.sheet-btn.danger{color:#ff6961}
.sheet-btn.acc{color:var(--accent)}
/* Clipped Workspace Slide Animations (never overlap sidebar!) */
@keyframes avSlideUp{from{opacity:.55;transform:translate3d(0,32px,0)}to{opacity:1;transform:translate3d(0,0,0)}}
@keyframes avSlideDown{from{opacity:.55;transform:translate3d(0,-32px,0)}to{opacity:1;transform:translate3d(0,0,0)}}
@keyframes avSlideLeft{from{opacity:.55;transform:translate3d(-38px,0,0)}to{opacity:1;transform:translate3d(0,0,0)}}
@keyframes avSlideRight{from{opacity:.55;transform:translate3d(38px,0,0)}to{opacity:1;transform:translate3d(0,0,0)}}
.anim-up{animation:avSlideUp .22s cubic-bezier(.22,1,.36,1)}
.anim-down{animation:avSlideDown .22s cubic-bezier(.22,1,.36,1)}
.anim-left{animation:avSlideLeft .22s cubic-bezier(.22,1,.36,1)}
.anim-right{animation:avSlideRight .22s cubic-bezier(.22,1,.36,1)}
/* Reader HUD — smooth gradient dimming scrims locked to viewport */
.rhud-top,.rhud-bot{position:fixed;left:0;right:0;z-index:95;display:flex;align-items:center;justify-content:space-between;gap:10px;transition:transform .2s ease,opacity .2s ease;pointer-events:auto;will-change:transform}
.rhud-top{top:0;padding:calc(env(safe-area-inset-top,0px) + 10px) 16px 28px;background:linear-gradient(to bottom,rgba(0,0,0,.86),rgba(0,0,0,.46) 58%,rgba(0,0,0,0));transform:translate3d(0,0,0)}
.rhud-bot{bottom:0;flex-direction:column;gap:8px;padding:24px 16px calc(env(safe-area-inset-bottom,0px) + 12px);background:linear-gradient(to top,rgba(0,0,0,.88),rgba(0,0,0,.52) 60%,rgba(0,0,0,0));transform:translate3d(0,0,0)}
.rhud-bot-row{display:flex;align-items:center;justify-content:space-between;gap:10px;width:100%}
.rhud-top.hide{transform:translate3d(0,-100%,0);opacity:0;pointer-events:none}
.rhud-bot.hide{transform:translate3d(0,100%,0);opacity:0;pointer-events:none}
.rscrub{width:100%;height:4px;accent-color:var(--accent);cursor:pointer;margin:0}
.rbtn{background:rgba(255,255,255,.14);color:#fff;padding:7px 12px;border-radius:9px;font-size:13px;font-weight:500;backdrop-filter:blur(8px);white-space:nowrap}
.rbtn:hover{background:rgba(255,255,255,.24)}
.rbtn:disabled{opacity:.35}
/* Scroll Mode: layout-width zoom with ZERO image CSS transitions (zero flash, zero jump!) */
.rscroll-vp{position:fixed;inset:0;height:100dvh;overflow-y:auto;overflow-x:hidden;-webkit-overflow-scrolling:touch;overscroll-behavior:contain;background:#000;z-index:60;touch-action:pan-y pan-x}
.rscroll-doc{width:960px;max-width:100vw;min-height:100%;background:#000;padding:0;margin:0 auto}
.rscroll-doc img{display:block;width:100%;height:auto;min-height:320px;margin:0;background:#09090a;user-select:none;-webkit-user-drag:none}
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
/* Paged Mode */
.rpaged{position:fixed;inset:0;z-index:60;background:#000;overflow:hidden;touch-action:none;display:flex;align-items:center;justify-content:center;user-select:none}
.rpaged img{max-width:100vw;max-height:100vh;width:auto;height:auto;object-fit:contain;display:block;transform-origin:center center;will-change:transform;-webkit-user-drag:none;pointer-events:none}
@media(max-width:760px){
  .app{flex-direction:column}
  .side{width:100%;height:auto;position:sticky;top:0;z-index:25;flex-direction:row;align-items:center;padding:10px 12px;background:rgba(24,24,27,.96);backdrop-filter:blur(12px);border-right:0;border-bottom:1px solid #2c2c30;gap:10px;flex-wrap:wrap}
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
  tab:'home', home:null, series:null, q:'', hq:'',
  reader:null,
  mode:localStorage.getItem('av_mode')||'scroll',
  fitMode:localStorage.getItem('av_fit')||'fit',
  hFit:false,
  scrollZoom:1,
  isZooming:false,
  hud:true, navSeq:0, selMode:false, selKeys:new Set(),
  savedScrollY:0,
  pz:{scale:1,tx:0,ty:0},
  lastTouchTs:0,
  pendingAnim:'',
  syncVer:0,
  io:null,
  preloadImgs:new Map()
};
const TAB_ORDER={home:0,favorites:1,all:2,search:3,history:4,archive:5};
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

function applyAccent(hex){if(hex)document.documentElement.style.setProperty('--accent',hex);}
function applyHomeBg(){
  const layer=$('home-bg-layer'), dim=$('home-bg-dim');
  if(!layer||!dim) return;
  const bg=S.home&&S.home.home_bg;
  const show=!S.reader && S.tab!=='series' && bg && bg.enabled;
  if(show){
    layer.style.display='block';
    layer.style.backgroundImage=`url('/api/home-bg?v=${bg.v||0}')`;
    layer.style.backgroundSize=bg.fit||'cover';
    dim.style.background=`rgba(0,0,0,${bg.dim??0.55})`;
  } else {
    layer.style.display='none';
  }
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
  const archCount=((S.home&&S.home.archived)||[]).length;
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
    if(S.tab===tab) render();
  }catch(_){}
}
async function refreshHome(){
  try{
    const r=await fetch('/api/home');
    S.home=await r.json();
    S.syncVer=S.home.sync_version||0;
    applyAccent(S.home.accent_hex);
    applyHomeBg();
  }catch(_){}
}
async function openSeries(id,animDir,fromPop){
  const seq=++S.navSeq;
  triggerViewAnim(animDir||'right');
  S.tab='series'; S.selMode=false; S.selKeys.clear(); setActiveNav('all');
  applyHomeBg();
  if(!fromPop) pushAppHistory({type:'series',id});
  const r=await fetch('/api/series/'+encodeURIComponent(id));
  if(seq!==S.navSeq) return;
  S.series=await r.json();
  render();
  window.scrollTo(0,0);
}
function render(){
  const v=$('view');
  if(!S.home){v.innerHTML='<div class="empty">Loading…</div>';return;}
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
          <button class="more" onclick="event.stopPropagation();openChapterMenu('${esc(it.series_id)}','${esc(it.chapter_key)}','${esc(it.chapter_title)}',0,0)">⋯</button>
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
          <button class="more" onclick="event.stopPropagation();openChapterMenu('${esc(it.series_id)}','${esc(it.chapter_key)}','${esc(it.chapter_title)}',0,0)">⋯</button>
        </div>`;
      }
      h+='</div></div>';
    }
    const nch=(S.home.new_chapters||[]).filter(nb=>secIds.has(nb.series_id));
    if(nch.length){
      h+=`<div class="sec"><div class="sec-head"><h2>${isNovels?'New Books':'New Chapters'}</h2><span class="link">Last 7 days</span></div><div class="hrow">`;
      for(const nb of nch){
        h+=`<div class="hcard-wrap">
          <button class="hcard" onclick="openSeries('${esc(nb.series_id)}')">
            <img class="hthumb" loading="lazy" src="/api/chapter-cover/${esc(nb.series_id)}/${encodeURIComponent(nb.latest_key)}">
            <div class="hmeta"><span class="nbadge">${esc(nb.badge)}</span><div class="htitle">${esc(nb.headline)}</div>
            <div class="hsub">${esc(nb.series_name)}</div><div class="hsub">${esc(nb.when)}</div></div>
          </button>
          <button class="more" onclick="event.stopPropagation();openSeriesMenu('${esc(nb.series_id)}','${esc(nb.series_name)}',0,0)">⋯</button>
        </div>`;
      }
      h+='</div></div>';
    }
    h+=`<div class="sec"><div class="sec-head"><h2>${isNovels?'Your Novels':'Your Manga'}</h2><button class="link" onclick="go('all')">See All</button></div>`;
    h+=renderSeriesGrid(secList,false);
    h+='</div>';
    v.innerHTML=h;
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
    v.innerHTML=h;
  } else if(S.tab==='all'){
    v.innerHTML=`<h1>${isNovels?'All Novels':'All Manga'}</h1>${renderSeriesGrid(secList,false)}`;
  } else if(S.tab==='archive'){
    const archList=sectionSeries(S.home.archived||[]);
    v.innerHTML=`<h1>Archive</h1>${archList.length?renderSeriesGrid(archList,true):'<div class="empty">Archive is empty. Tap ⋯ → Archive Series on any work.</div>'}`;
  } else if(S.tab==='search'){
    const ql=S.q.trim().toLowerCase();
    const list=secList.filter(s=>!ql||s.name.toLowerCase().includes(ql));
    v.innerHTML=`<h1>Search</h1><input id="sin" class="search-in" placeholder="Search…" value="${esc(S.q)}" oninput="S.q=this.value;renderSearchResults()"><div id="sres">${renderSeriesGrid(list,false)}</div>`;
    const inp=$('sin'); if(inp){inp.focus();inp.setSelectionRange(inp.value.length,inp.value.length);}
  } else if(S.tab==='history'){
    v.innerHTML=`<h1>History</h1><input id="hin" class="search-in" placeholder="Search history…" value="${esc(S.hq)}" oninput="S.hq=this.value;renderHistoryList()"><div id="hlist">${buildHistoryHtml()}</div>`;
  } else if(S.tab==='series' && S.series){
    const s=S.series;
    const backAction=s.parent_id?`openSeries('${esc(s.parent_id)}','left')`:`go('home')`;
    let h=`<div class="head-bar"><button class="back" onclick="${backAction}">‹</button><h1>${esc(s.name)}</h1>`;
    if(S.selMode){
      h+=`<button class="pill" onclick="selAll()">All</button>
          <button class="pill acc" onclick="bulkMark(true)">Read (${S.selKeys.size})</button>
          <button class="pill" onclick="bulkMark(false)">Unread</button>
          <button class="pill on" onclick="S.selMode=false;S.selKeys.clear();render()">Done</button>`;
    } else {
      if(s.resume_key) h+=`<button class="pill acc" onclick="openReader('${esc(s.id)}','${esc(s.resume_key)}')">Resume</button>`;
      h+=`<button class="pill" onclick="S.selMode=true;S.selKeys.clear();render()">Select</button>`;
      h+=`<button class="pill" onclick="openDownloadSheet('${esc(s.id)}','${esc(s.name)}')">Download</button>`;
      h+=`<button class="pill" onclick="openSeriesMenu('${esc(s.id)}','${esc(s.name)}',${s.is_favorite?1:0},0)">⋯</button>`;
    }
    h+=`</div><div class="hsub" style="margin-bottom:18px">${s.completed_count}/${s.total_chapters} read</div><div class="pgrid">`;
    for(const ch of s.chapters){
      if(ch.is_folder){
        const cov=`/api/cover/${esc(ch.sub_series_id)}`;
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
      const cov=`/api/chapter-cover/${esc(s.id)}/${encodeURIComponent(ch.key)}`;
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
        <div class="pmeta">${subHtml}<button class="more" onclick="openChapterMenu('${esc(s.id)}','${esc(ch.key)}','${esc(ch.title)}',${ch.completed?1:0},${ch.is_favorite?1:0})">⋯</button></div>
      </div>`;
    }
    h+='</div>';
    v.innerHTML=h;
  }
  applyViewAnim();
}
function renderSearchResults(){
  const ql=S.q.trim().toLowerCase();
  const list=sectionSeries().filter(s=>!ql||s.name.toLowerCase().includes(ql));
  const el=$('sres'); if(el) el.innerHTML=renderSeriesGrid(list,false);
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
      ? `<span class="hdone">✓ ${esc(badge)}Read</span>`
      : `<span class="haccent">${esc(badge)}${it.total_pages?Math.round(((it.page+1)/it.total_pages)*100)+'% · ':''}P.${it.page+1}</span>`;
    const click=it.exists&&it.series_id?`onclick="openReader('${esc(it.series_id)}','${esc(it.chapter_key)}')"`:'';
    const del=it.exists?'':'<span class="tag-del">Deleted</span>';
    return `<button class="hist-row" ${click}>${img}<div class="hmeta"><div class="htitle">${esc(it.chapter_title)}</div><div class="hsub">${esc(it.folder_name)}</div><div class="hsub">${esc(it.when)}</div></div>${st}${del}</button>`;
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
    <div class="pmeta"><span>${s.completed_count}/${s.total_chapters} read</span><button class="more" onclick="openSeriesMenu('${esc(s.id)}','${esc(s.name)}',${s.is_favorite?1:0},${isArch?1:0})">⋯</button></div>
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
  await openSeries(S.series.id,'',true);
}

/* Modals / Action Sheets */
function closeModal(){$('modal-root').innerHTML='';}
function openSeriesMenu(sid,name,isFav,isArch){
  $('modal-root').innerHTML=`<div class="backdrop" onclick="if(event.target===this)closeModal()"><div class="sheet">
    <div class="sheet-title">${esc(name)}</div>
    <div class="sheet-sub">Series</div>
    <button class="sheet-btn" onclick="toggleFav('${esc(sid)}','')">${isFav?'Remove from Favorites':'Add to Favorites'}<span>★</span></button>
    <button class="sheet-btn" onclick="toggleArchive('${esc(sid)}')">${isArch?'Unarchive Series':'Archive Series'}<span>▣</span></button>
    <button class="sheet-btn acc" onclick="openDownloadSheet('${esc(sid)}','${esc(name)}')">Download Series (iPad / iOS)<span>↓</span></button>
    <button class="sheet-btn danger" onclick="hideItem('${esc(sid)}','')">Hide Series<span>✕</span></button>
    <button class="sheet-btn" onclick="closeModal()">Cancel</button>
  </div></div>`;
}
function openChapterMenu(sid,ckey,title,isDone,isFav){
  $('modal-root').innerHTML=`<div class="backdrop" onclick="if(event.target===this)closeModal()"><div class="sheet">
    <div class="sheet-title">${esc(title)}</div>
    <div class="sheet-sub">Chapter / Volume</div>
    <button class="sheet-btn" onclick="markOne('${esc(sid)}','${esc(ckey)}',${isDone?0:1})">${isDone?'Mark as Unread':'Mark as Read'}<span>✓</span></button>
    <button class="sheet-btn" onclick="toggleFav('${esc(sid)}','${esc(ckey)}')">${isFav?'Remove from Favorites':'Add to Favorites'}<span>★</span></button>
    <a class="sheet-btn acc" href="/api/download/${esc(sid)}/${encodeURIComponent(ckey)}" download onclick="closeModal()">Download<span>↓</span></a>
    <button class="sheet-btn" onclick="hideItem('${esc(sid)}','${esc(ckey)}')">Hide<span>◌</span></button>
    <button class="sheet-btn danger" onclick="deleteChapter('${esc(sid)}','${esc(ckey)}','${esc(title)}')">Delete<span>🗑</span></button>
    <button class="sheet-btn" onclick="closeModal()">Cancel</button>
  </div></div>`;
}
async function markOne(sid,ckey,done){
  closeModal();
  await fetch('/api/mark-read',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:sid,ch_keys:[ckey],completed:!!done,device:CLIENT_DEVICE})});
  await refreshHome();
  if(S.tab==='series'&&S.series) await openSeries(S.series.id,'',true); else render();
}
async function toggleFav(sid,ckey){
  closeModal();
  await fetch('/api/favorite',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:sid,ch_key:ckey||null})});
  await refreshHome();
  if(S.tab==='series'&&S.series) await openSeries(S.series.id,'',true); else render();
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
  if(ckey&&S.tab==='series'&&S.series) await openSeries(S.series.id,'',true); else go('home',true);
}
async function deleteChapter(sid,ckey,title){
  if(!confirm(`Move "${title}" to Trash?`)) return;
  closeModal();
  await fetch('/api/delete',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({series_id:sid,ch_key:ckey})});
  await refreshHome();
  if(S.tab==='series'&&S.series) await openSeries(S.series.id,'',true); else render();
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

/* Rock-Solid Manga Reader (Anchor-Preserving Layout-Width Zoom + Focal Pinch + Smooth Preload) */
let progTimer=null, scrollHandler=null;
function sendProgress(beacon){
  if(!S.reader) return;
  const r=S.reader;
  const done=r.page_count>0 && r.page>=r.page_count-1;
  const body=JSON.stringify({series_id:r.sid,ch_key:r.key,page:r.page,total_pages:r.page_count,completed:done,device:CLIENT_DEVICE});
  if(beacon && navigator.sendBeacon){
    navigator.sendBeacon('/api/progress',new Blob([body],{type:'application/json'}));
  } else {
    fetch('/api/progress',{method:'POST',headers:{'Content-Type':'application/json'},body});
  }
}
function scheduleProgress(){clearTimeout(progTimer);progTimer=setTimeout(()=>sendProgress(false),600);}
window.addEventListener('beforeunload',()=>sendProgress(true));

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
function preloadPagedNeighbors(p){
  if(!S.reader || S.mode!=='paged') return;
  const r=S.reader;
  const enc=encodeURIComponent(r.key);
  const want=new Set([p-2,p-1,p,p+1,p+2,p+3].filter(i=>i>=0 && i<r.page_count));
  for(const idx of want){
    if(!S.preloadImgs.has(idx)){
      const im=new Image();
      im.decoding='async';
      im.src=pageUrl(r.sid,enc,idx);
      S.preloadImgs.set(idx,im);
    }
  }
  for(const [k,im] of [...S.preloadImgs.entries()]){
    if(Math.abs(k-p)>4){im.src='';S.preloadImgs.delete(k);}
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
      if(img.offsetHeight>80) img.style.minHeight=img.offsetHeight+'px';
      img.src='';
      img.removeAttribute('src');
    }
  }
}

/* Anchor-preserving layout-width zoom for Scroll Mode (ZERO jump up/down, ZERO flash!) */
function scrollBaseWidth(vp){
  const vw=vp.clientWidth||window.innerWidth;
  if(S.hFit || S.fitMode==='full') return vw;
  if(S.fitMode==='wide') return Math.min(vw,1280);
  return Math.min(vw,960);
}
function applyScrollZoom(nextZoom,focusClientX,focusClientY){
  const vp=$('rsc-vp'), sc=$('rsc');
  if(!vp||!sc) return;
  const vw=vp.clientWidth||window.innerWidth;
  const vh=vp.clientHeight||window.innerHeight;
  const fx=(focusClientX==null)?vw/2:focusClientX;
  const fy=(focusClientY==null)?vh/2:focusClientY;

  nextZoom=Math.max(0.45,Math.min(3.0,nextZoom));
  const targetW=Math.max(180,Math.round(scrollBaseWidth(vp)*nextZoom));

  // Snapshot exact anchor image + fractional offset BEFORE width change
  const imgs=sc.querySelectorAll('img');
  const probeY=vp.scrollTop+fy;
  let anchorImg=imgs[0]||null;
  for(let i=0;i<imgs.length;i++){
    if(imgs[i].offsetTop<=probeY) anchorImg=imgs[i]; else break;
  }
  const fracY=anchorImg?(probeY-anchorImg.offsetTop)/Math.max(1,anchorImg.offsetHeight):0;
  const fracX=(vp.scrollLeft+fx)/Math.max(1,sc.offsetWidth||vw);

  S.isZooming=true;
  S.scrollZoom=nextZoom;
  sc.style.width=targetW+'px';
  sc.style.maxWidth='none';
  vp.style.overflowX=(targetW>vw+2)?'auto':'hidden';

  // Restore exact anchor position synchronously in the same frame!
  if(anchorImg){
    vp.scrollTop=Math.max(0,anchorImg.offsetTop+fracY*anchorImg.offsetHeight-fy);
  }
  vp.scrollLeft=(targetW>vw+2)?Math.max(0,fracX*targetW-fx):0;
  requestAnimationFrame(()=>{S.isZooming=false;});
}
function cycleFit(){
  S.hFit=false;
  S.fitMode=S.fitMode==='fit'?'wide':S.fitMode==='wide'?'full':'fit';
  localStorage.setItem('av_fit',S.fitMode);
  const btn=$('fit-btn');
  if(btn) btn.textContent=S.fitMode==='fit'?'Fit':S.fitMode==='wide'?'Wide':'Full';
  applyScrollZoom(1);
}
function toggleScrollDoubleTap(fx,fy){
  const vp=$('rsc-vp'); if(!vp) return;
  if(Math.abs(S.scrollZoom-1)>0.06){
    S.hFit=true;
    applyScrollZoom(1,fx,fy);
  } else if(!S.hFit && vp.clientWidth>980){
    S.hFit=true;
    applyScrollZoom(1,fx,fy);
  } else {
    S.hFit=true;
    applyScrollZoom(1.65,fx,fy);
  }
  const btn=$('fit-btn');
  if(btn) btn.textContent=S.hFit?'Fit W':S.fitMode==='fit'?'Fit':S.fitMode==='wide'?'Wide':'Full';
}

async function openReader(sid,key){
  const res=await fetch(`/api/read/${esc(sid)}/${encodeURIComponent(key)}/info`);
  if(!res.ok) return;
  const info=await res.json();
  if(!S.reader){
    S.savedScrollY=window.scrollY;
    pushAppHistory({type:'reader',sid,key});
  }
  releaseReaderImages();
  S.reader={sid,key,...info,page:info.page||0};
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
function detachScrollHandler(){
  const vp=$('rsc-vp');
  if(scrollHandler && vp){vp.removeEventListener('scroll',scrollHandler);}
  if(scrollHandler){window.removeEventListener('scroll',scrollHandler);scrollHandler=null;}
}
function closeReader(fromPop){
  detachScrollHandler();
  sendProgress(true);
  releaseReaderImages();
  S.reader=null;
  $('reader-root').innerHTML='';
  document.documentElement.style.overflow='';
  document.body.style.overflow='';
  $('app-shell').style.display='';
  window.scrollTo(0,S.savedScrollY||0);
  if(!fromPop && history.state && history.state.type==='reader'){try{history.back();}catch(_){}}
  triggerViewAnim('left');
  applyHomeBg();
  refreshHome().then(()=>{if(S.series)openSeries(S.series.id,'left',true);else render();});
}
function toggleHud(){S.hud=!S.hud;document.querySelectorAll('.rhud-top,.rhud-bot').forEach(el=>el.classList.toggle('hide',!S.hud));}
function toggleMode(){S.mode=S.mode==='scroll'?'paged':'scroll';localStorage.setItem('av_mode',S.mode);S.pz={scale:1,tx:0,ty:0};S.scrollZoom=1;renderReader();}
function updatePageIndicators(p){
  const lbl=$('rpage-lbl'); if(lbl && S.reader) lbl.textContent=`${p+1} / ${S.reader.page_count}`;
  const scr=$('rscrub'); if(scr) scr.value=p;
}
function onScrubPage(val){
  if(!S.reader) return;
  const p=Math.max(0,Math.min(S.reader.page_count-1,Number(val)||0));
  if(S.mode==='paged'){
    setPage(p);
  } else {
    S.reader.page=p;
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
function updatePagedEoc(){
  const bar=$('rpaged-eoc');
  if(!bar||!S.reader) return;
  bar.style.display=(S.reader.page>=S.reader.page_count-1)?'flex':'none';
}
function setPage(p){
  if(!S.reader) return;
  p=Math.max(0,Math.min(S.reader.page_count-1,p));
  S.reader.page=p;
  S.pz={scale:1,tx:0,ty:0};
  updatePageIndicators(p);
  const img=$('rpaged-img');
  if(img){
    img.style.transition='none';
    img.src=pageUrl(S.reader.sid,encodeURIComponent(S.reader.key),p);
    applyPzTransform(img,false);
  }
  preloadPagedNeighbors(p);
  updatePagedEoc();
  scheduleProgress();
}

/* Bounded Focal-Point Pinch & Pan for Paged Mode (0.45x..4.5x; horizontal pan locked <= 1.01) */
function clampPz(img){
  const vw=window.innerWidth, vh=window.innerHeight;
  if(S.pz.scale<=1.01){S.pz.tx=0;S.pz.ty=0;return;}
  const bw=img.offsetWidth||vw, bh=img.offsetHeight||vh;
  const maxX=Math.max(0,(bw*S.pz.scale-vw)/2);
  const maxY=Math.max(0,(bh*S.pz.scale-vh)/2);
  S.pz.tx=Math.max(-maxX,Math.min(maxX,S.pz.tx));
  S.pz.ty=Math.max(-maxY,Math.min(maxY,S.pz.ty));
}
function applyPzTransform(img,smooth){
  if(!img) return;
  img.style.transition=smooth?'transform .22s cubic-bezier(.22,1,.36,1)':'none';
  img.style.transform=`translate3d(${S.pz.tx}px,${S.pz.ty}px,0) scale(${S.pz.scale})`;
}
function zoomPagedBy(factor){
  const img=$('rpaged-img'); if(!img) return;
  S.pz.scale=Math.max(0.45,Math.min(4.5,S.pz.scale*factor));
  clampPz(img);
  applyPzTransform(img,true);
}
function toggleHorizontalFitZoom(img,tapY){
  const vw=window.innerWidth;
  const bw=Math.max(1,img.offsetWidth||vw);
  const fitW=Math.min(4.5,vw/bw);
  if(Math.abs(S.pz.scale-1)>0.06){
    S.pz.scale=1; S.pz.tx=0; S.pz.ty=0;
  } else {
    const target=fitW>1.06?fitW:1.85;
    const my=(tapY??window.innerHeight/2)-window.innerHeight/2;
    S.pz.scale=target; S.pz.tx=0; S.pz.ty=-my*(target-1);
    clampPz(img);
  }
  applyPzTransform(img,true);
}
function bindPagedGestures(stage,img){
  let lastTapT=0, lastTapX=0, lastTapY=0, tapTimer=null;
  let mode='', startX=0, startY=0, startTx=0, startTy=0, startDist=0, startScale=1, swipeDx=0;
  const dist=(a,b)=>Math.hypot(a.clientX-b.clientX,a.clientY-b.clientY);

  stage.addEventListener('touchstart',e=>{
    S.lastTouchTs=Date.now();
    if(e.touches.length===2){
      mode='pinch'; clearTimeout(tapTimer);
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
      const next=Math.max(0.45,Math.min(4.5,startScale*(d/startDist)));
      if(next<=1.01){
        S.pz.scale=next; S.pz.tx=0; S.pz.ty=0;
      } else {
        const ratio=next/startScale;
        const mx=cx-window.innerWidth/2, my=cy-window.innerHeight/2;
        S.pz.scale=next;
        S.pz.tx=startTx*ratio+(mx-mx*ratio)+(cx-startX);
        S.pz.ty=startTy*ratio+(my-my*ratio)+(cy-startY);
      }
      clampPz(img); applyPzTransform(img,false);
    } else if(mode==='one' && e.touches.length===1){
      const dx=e.touches[0].clientX-startX, dy=e.touches[0].clientY-startY;
      if(S.pz.scale>1.02){
        e.preventDefault();
        S.pz.tx=startTx+dx; S.pz.ty=startTy+dy;
        clampPz(img); applyPzTransform(img,false);
      } else {
        e.preventDefault(); swipeDx=dx;
        img.style.transition='none';
        img.style.transform=`translate3d(${dx*0.65}px,0,0) scale(${S.pz.scale})`;
      }
    }
  },{passive:false});

  stage.addEventListener('touchend',e=>{
    S.lastTouchTs=Date.now();
    if(mode==='pinch'){
      if(e.touches.length<2){
        mode='';
        if(S.pz.scale>0.95 && S.pz.scale<1.05){S.pz.scale=1;S.pz.tx=0;S.pz.ty=0;}
        clampPz(img); applyPzTransform(img,true);
      }
      return;
    }
    if(mode==='one'){
      mode='';
      const t=e.changedTouches[0];
      const moved=Math.hypot(t.clientX-startX,t.clientY-startY);
      if(moved<12){
        const now=Date.now();
        if(now-lastTapT<280 && Math.hypot(t.clientX-lastTapX,t.clientY-lastTapY)<30){
          clearTimeout(tapTimer); lastTapT=0;
          toggleHorizontalFitZoom(img,t.clientY);
        } else {
          lastTapT=now; lastTapX=t.clientX; lastTapY=t.clientY;
          tapTimer=setTimeout(()=>{
            const x=t.clientX/window.innerWidth;
            if(x<0.25) setPage(S.reader.page-1);
            else if(x>0.75) setPage(S.reader.page+1);
            else toggleHud();
          },250);
        }
      } else if(S.pz.scale<=1.02){
        if(swipeDx<-55 && S.reader.page<S.reader.page_count-1) setPage(S.reader.page+1);
        else if(swipeDx>55 && S.reader.page>0) setPage(S.reader.page-1);
        else applyPzTransform(img,true);
      }
    }
  },{passive:true});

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
    if(Date.now()-S.lastTouchTs<500) return;
    toggleHorizontalFitZoom(img,e.clientY);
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

if(window.visualViewport){
  const pinHud=()=>{
    const top=$('rhud-top'), bot=$('rhud-bot');
    if(!top||!bot||!S.reader) return;
    const vv=window.visualViewport;
    if(!top.classList.contains('hide')) top.style.top=vv.offsetTop+'px';
    if(!bot.classList.contains('hide')) bot.style.bottom=Math.max(0,window.innerHeight-(vv.offsetTop+vv.height))+'px';
  };
  window.visualViewport.addEventListener('resize',pinHud);
  window.visualViewport.addEventListener('scroll',pinHud);
}

function renderReader(){
  detachScrollHandler();
  releaseReaderImages();
  const r=S.reader; if(!r) return;
  const enc=encodeURIComponent(r.key);
  const top=`<div id="rhud-top" class="rhud-top ${S.hud?'':'hide'}">
    <button class="rbtn" onclick="closeReader()">‹ Back</button>
    <div style="font-weight:600;font-size:14px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;direction:ltr;unicode-bidi:isolate">${esc(r.title)}</div>
    <div style="display:flex;gap:6px">
      <button class="rbtn" onclick="toggleMode()">${S.mode==='scroll'?'Paged':'Scroll'}</button>
      <a class="rbtn" href="/api/download/${esc(r.sid)}/${enc}" download>↓</a>
    </div>
  </div>`;
  const midExtra=S.mode==='scroll'
    ? `<button class="rbtn" id="fit-btn" onclick="cycleFit()">${S.hFit?'Fit W':S.fitMode==='fit'?'Fit':S.fitMode==='wide'?'Wide':'Full'}</button>`
    : `<div style="display:flex;gap:4px"><button class="rbtn" onclick="zoomPagedBy(1/1.25)">−</button><button class="rbtn" onclick="zoomPagedBy(1.25)">+</button></div>`;
  const bot=`<div id="rhud-bot" class="rhud-bot ${S.hud?'':'hide'}">
    <input id="rscrub" class="rscrub" type="range" min="0" max="${Math.max(0,r.page_count-1)}" value="${r.page}" oninput="onScrubPage(this.value)">
    <div class="rhud-bot-row">
      <button class="rbtn" ${r.prev_key?`onclick="openReader('${esc(r.sid)}','${esc(r.prev_key)}')"`:'disabled'}>Prev</button>
      <span id="rpage-lbl" style="font-size:13px;color:rgba(255,255,255,.88)">${r.page+1} / ${r.page_count}</span>
      ${midExtra}
      <button class="rbtn" ${r.next_key?`onclick="openReader('${esc(r.sid)}','${esc(r.next_key)}')"`:'disabled'}>Next</button>
    </div>
  </div>`;

  if(S.mode==='scroll'){
    let imgs='';
    for(let i=0;i<r.page_count;i++){
      const src=pageUrl(r.sid,enc,i);
      const eager=(i>=r.page-3 && i<=r.page+6);
      imgs+=`<img data-i="${i}" data-src="${src}" decoding="async" ${eager?`src="${src}"`:''}>`;
    }
    const eoc=`<div class="eoc">
      <div class="eoc-title">End of Chapter</div>
      <div class="eoc-ch">${esc(r.title)}</div>
      <div class="eoc-btns">
        <button class="eoc-btn" ${r.prev_key?`onclick="openReader('${esc(r.sid)}','${esc(r.prev_key)}')"`:'disabled'}>← Previous Chapter</button>
        <button class="eoc-btn primary" ${r.next_key?`onclick="openReader('${esc(r.sid)}','${esc(r.next_key)}')"`:'disabled'}>Next Chapter →</button>
      </div>
      <button class="pill" style="margin-top:6px" onclick="closeReader()">Back to Series</button>
    </div>`;
    $('reader-root').innerHTML=`${top}<div class="rscroll-vp" id="rsc-vp"><div class="rscroll-doc" id="rsc">${imgs}${eoc}</div></div>${bot}`;
    const vp=$('rsc-vp');
    const sc=$('rsc');
    sc.style.width=scrollBaseWidth(vp)+'px';

    if('IntersectionObserver' in window){
      S.io=new IntersectionObserver(entries=>{
        if(S.isZooming) return;
        for(const en of entries){
          const img=en.target;
          const idx=Number(img.dataset.i||0);
          if(en.isIntersecting){
            if(!img.getAttribute('src')){img.setAttribute('src',img.dataset.src);}
            img.onload=()=>{if(img.offsetHeight>80) img.style.minHeight=img.offsetHeight+'px';};
          } else if(img.getAttribute('src') && Math.abs(idx-r.page)>12){
            if(img.offsetHeight>80) img.style.minHeight=img.offsetHeight+'px';
            img.src='';
            img.removeAttribute('src');
          }
        }
      },{root:vp,rootMargin:'6000px 0px'});
      sc.querySelectorAll('img').forEach(img=>S.io.observe(img));
    }
    warmScrollWindow(r.page);

    // True anchor-preserving pinch zoom (0.45x..3.0x) + Ctrl+wheel zoom + clean zero-flash double-tap
    let tx=0,ty=0,moved=false,lastTapT=0,tapTimer=null;
    let pMode='',pStartD=0,pStartZ=1,pCx=0,pCy=0;
    const pDist=(a,b)=>Math.hypot(a.clientX-b.clientX,a.clientY-b.clientY);
    vp.addEventListener('touchstart',e=>{
      S.lastTouchTs=Date.now();
      if(e.touches.length===2){
        pMode='pinch'; moved=true; clearTimeout(tapTimer);
        pStartD=pDist(e.touches[0],e.touches[1])||1;
        pStartZ=S.scrollZoom;
        pCx=(e.touches[0].clientX+e.touches[1].clientX)/2;
        pCy=(e.touches[0].clientY+e.touches[1].clientY)/2;
      } else if(e.touches.length===1){
        pMode='one'; tx=e.touches[0].clientX; ty=e.touches[0].clientY; moved=false;
      }
    },{passive:true});
    vp.addEventListener('touchmove',e=>{
      if(pMode==='pinch' && e.touches.length===2){
        e.preventDefault();
        const d=pDist(e.touches[0],e.touches[1]);
        const cx=(e.touches[0].clientX+e.touches[1].clientX)/2;
        const cy=(e.touches[0].clientY+e.touches[1].clientY)/2;
        applyScrollZoom(pStartZ*(d/pStartD),cx||pCx,cy||pCy);
      } else if(pMode==='one' && e.touches.length===1){
        if(Math.hypot(e.touches[0].clientX-tx,e.touches[0].clientY-ty)>10) moved=true;
      }
    },{passive:false});
    vp.addEventListener('touchend',e=>{
      S.lastTouchTs=Date.now();
      if(pMode==='pinch'){
        if(e.touches.length<2){
          pMode='';
          if(S.scrollZoom>0.95 && S.scrollZoom<1.05){applyScrollZoom(1);}
        }
        return;
      }
      if(moved||e.target.closest('button,a,input')) return;
      const t=e.changedTouches[0];
      const now=Date.now();
      if(now-lastTapT<280){
        clearTimeout(tapTimer); lastTapT=0;
        toggleScrollDoubleTap(t.clientX,t.clientY);
      } else {
        lastTapT=now;
        tapTimer=setTimeout(()=>toggleHud(),240);
      }
      moved=false;
    },{passive:true});
    vp.addEventListener('wheel',e=>{
      if(!e.ctrlKey && !e.metaKey) return;
      e.preventDefault();
      applyScrollZoom(S.scrollZoom*(e.deltaY<0?1.15:1/1.15),e.clientX,e.clientY);
    },{passive:false});
    sc.addEventListener('dblclick',e=>{
      if(Date.now()-S.lastTouchTs<500 || e.target.closest('button,a,input')) return;
      clearTimeout(tapTimer);
      toggleScrollDoubleTap(e.clientX,e.clientY);
    });
    scrollHandler=()=>{
      if(!S.reader || S.isZooming) return;
      const mid=vp.scrollTop+vp.clientHeight*0.35;
      const children=sc.querySelectorAll('img');
      let best=r.page;
      for(let i=0;i<children.length;i++){
        if(children[i].offsetTop<=mid) best=i; else break;
      }
      if(best!==r.page){r.page=best;updatePageIndicators(best);warmScrollWindow(best);scheduleProgress();}
    };
    vp.addEventListener('scroll',scrollHandler,{passive:true});
    if(r.page>0){
      setTimeout(()=>{const t=sc.querySelector(`img[data-i="${r.page}"]`);if(t)vp.scrollTop=t.offsetTop;},140);
    } else {
      vp.scrollTop=0;
    }
  } else {
    const src=pageUrl(r.sid,enc,r.page);
    const eocBar=`<div class="rpaged-eoc" id="rpaged-eoc" style="display:${r.page>=r.page_count-1?'flex':'none'}">
      <button class="rbtn" ${r.prev_key?`onclick="openReader('${esc(r.sid)}','${esc(r.prev_key)}')"`:'disabled'}>← Previous</button>
      <button class="rbtn" style="background:var(--accent)" ${r.next_key?`onclick="openReader('${esc(r.sid)}','${esc(r.next_key)}')"`:'disabled'}>Next Chapter →</button>
    </div>`;
    $('reader-root').innerHTML=`${top}<div class="rpaged" id="rpaged"><img id="rpaged-img" src="${src}"></div>${eocBar}${bot}`;
    bindPagedGestures($('rpaged'),$('rpaged-img'));
    preloadPagedNeighbors(r.page);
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
      if(S.tab==='series'&&S.series) await openSeries(S.series.id,'',true); else render();
    }
  }catch(_){}
}
setInterval(checkSyncVersion,15000);
document.addEventListener('visibilitychange',()=>{if(!document.hidden) checkSyncVersion();});

document.querySelectorAll('#sec-switch button').forEach(b=>b.classList.toggle('active',b.dataset.sec===S.sec));
go('home',true);
</script>
</body>
</html>
"##;
