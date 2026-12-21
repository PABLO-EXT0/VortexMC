function prefsPage(id,v) {
  const groups = [
    ['Appearance',[['appearance','Theme'],['wallpapers','Wallpapers'],['presets','Presets']]],
    ['Interface',[['interface','Interface'],['taborder','Tab order & visibility'],['startup','Home & startup'],['motion','Motion']]],
    ['Game',[['launcher','Launcher'],['java','Java'],['dlsettings','Downloads']]],
    ['Data',[['storage','Storage'],['usage','Usage'],['security','Security & privacy'],['audit','Audit log']]],
    ['Application',[['updates','Updates'],['about','About']]]
  ];
  const all=groups.flatMap(g=>g[1]), title=(all.find(x=>x[0]===id)||all[0])[1];
  const R=(name,value,kind='select',hint='')=>({name,value,kind,hint});
  const T=(n,on,h='')=>R(n,on?'On':'Off','toggle',h);
  const A=(n,val,go='')=>({...R(n,val,'action'),go});
  const pages={
    appearance:[['Theme',[R('Theme preset','Default'),R('Accent color',colors[wall].toUpperCase(),'color'),R('Glass intensity','75%','range'),R('Backdrop blur','Medium'),A('Restore appearance','Reset')]]],
    wallpapers:[['Background',[R('Rotate wallpaper','Off'),T('Match accent to wallpaper',true),R('Background dimming','50%','range')]]],
    presets:[['Theme presets',[R('Current theme','Default'),R('Theme name','My theme','field'),A('Save current look','Save preset')]],['Theme files',[A('Import a theme','Import'),A('Share this theme','Export'),A('Themes folder','Open folder')]]],
    interface:[['Window & navigation',[A('Tab order & visibility','Edit tabs','taborder'),R('Title bar','Integrated','select','Takes effect on the next launch')]]],
    taborder:[['Tab order and visibility',['Home','Discover','Instances','Servers','Horizon','Skins & Capes','Accounts'].map(n=>R(n,'↑  ↓','tab'))]],
    startup:[['Home & startup',[R('Start on','Home'),T('Show splash screen',true,'Takes effect on the next launch'),T('Home scenery',true),T('Show skin and greeting on Home',false),T('Player model',false),A('Skin & cape','Manage skins','skins')]]],
    motion:[['Motion',[R('Motion style','Lively','segments'),T('Reduce motion',false),T('Reduce transparency',false),T('Lite mode',false)]]],
    launcher:[['Launcher behavior',[T('Minimize while playing',true),T('Prefetch version information',true),T('System tray icon',true),T('Keep running on close',false),T('Discord Rich Presence',true),R('Show on Discord','Just that I am playing')]]],
    java:[['Runtime selection',[R('Java version','21'),A('Managed runtime','Install')]],['Detected runtimes',[R('Java 21','Installed','status','Managed runtime'),R('Java 17','Installed','status','Managed runtime')]]],
    dlsettings:[['Network',[R('Parallel downloads','4','step'),R('Interrupted downloads','Resume automatically','select','After launcher restart')]]],
    storage:[['Files',[A('Data folder','Open folder'),A('Disk usage','View breakdown','usage')]],['Trash',[R('Trash retention','30 days','step'),R('Trash size limit','2048 MB','step'),A('Deleted items','Open trash','trash')]],['Backups',[T('Back up worlds when the game closes',true),R('Automatic backups kept per world','3','step')]],['Setup',[A('Initial setup','Run again')]]],
    usage:[['Disk usage',[R('Instances','18.4 GB','usage'),R('Worlds','4.2 GB','usage'),R('Java runtimes','1.6 GB','usage'),R('Backups','2.8 GB','usage'),R('Screenshots','640 MB','usage'),R('Trash','320 MB','usage')]]],
    security:[['Protection status',[R('All protections active','Active','status')]],['Security & privacy',[A('Protections','View checks'),A('Audit log','View activity','audit'),A('Cached files','Clear caches'),A('Saved sessions','Forget sign-ins'),A('Redacted diagnostics','Export ZIP')]]],
    audit:[['Recent activity',[R('Settings saved','Today','event','Appearance'),R('Runtime verified','Today','event','Java 21'),R('Launcher started','Today','event','VortexMC')]],['Audit log',[A('Audit log','Clear audit log')]]],
    updates:[['Launcher updates',[R('Up to date','Current','status'),T('Check automatically',true),R('Last checked','Today','action'),A('Release notes','What changed')]]],
    about:[['VortexMC',[R('Version','1.3.3','status','Desktop launcher · Rust + Slint'),R('Platform','Linux','status'),A('Application data','Open folder'),A('Diagnostics','Show log','logs'),A('Slint','About Slint')]]]
  };
  const esc=s=>String(s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
  const link=(key,label)=>'<button class="pref-link '+(key===id?'pref-active':'')+'" data-go="'+esc(key)+'">'+esc(label)+'</button>';
  const search='<div class="pref-search">'+ico('search',20)+'<input aria-label="Search settings" placeholder="Search settings" readonly></div>';
  const fullNav=groups.map(([g,items])=>'<div class="pref-navgroup"><div class="pref-caption">'+g+'</div><div class="pref-links">'+items.map(([k,n])=>link(k,n)).join('')+'</div></div>').join('');
  
  const which=groups.findIndex(g=>g[1].some(x=>x[0]===id));
  const symbol=['palette','panel-left','gamepad-2','database','box'];
  const primaryNav=groups.map(([g,items],i)=>'<button data-go="'+items[0][0]+'" class="pref-link '+(i===which?'pref-active':'')+'">'+ico(symbol[i],22)+g+'</button>').join('');
  const tabs='<div class="pref-tabs">'+groups[which][1].map(([k,n])=>link(k,n)).join('')+'</div>';
  const control=r=>{
    if(r.kind==='tab')return '<div class="row">'+ico('eye',19)+ico('arrow-up',18)+ico('arrow-down',18)+'</div>';
    if(r.kind==='step')return '<div class="pref-control row">'+ico('minus',15)+r.value+ico('plus',15)+'</div>';
    const value=esc(r.value), go=r.kind==='action'&&r.go?' data-go="'+esc(r.go)+'"':'';
    if(r.kind==='toggle') return '<span class="pref-switch '+(r.value==='Off'?'pref-off':'')+'" aria-label="'+value+'"><i></i></span>';
    if(r.kind==='range') return '<span class="pref-range" style="--level:' + r.value + '"><i></i></span><span class="pref-value">'+value+'</span>';
    if(r.kind==='color') return '<span class="pref-swatch"></span><span class="pref-value">'+value+'</span>';
    if(r.kind==='usage') return '<span class="pref-meter"><i style="width:'+({'Instances':90,'Worlds':42,'Java runtimes':24,'Backups':34,'Screenshots':14,'Trash':8}[r.name]||10)+'%"></i></span><span class="pref-value">'+value+'</span>';
    if(['status','event'].includes(r.kind)) return '<span class="pref-value">'+value+'</span>';
    if(r.kind==='segments') return '<span class="pref-segments"><b>Lively</b><span>Subtle</span></span>';
    return '<button class="pref-control"'+go+'>'+value+(r.kind==='select'?' ▾':'')+'</button>';
  };
  const row=r=>'<div class="pref-row"><div class="pref-label"><strong>'+esc(r.name)+'</strong>'+(r.hint?'<small>'+esc(r.hint)+'</small>':'')+'</div><div class="pref-controlwrap">'+control(r)+'</div></div>';
  const walls='<div class="pref-wallgrid">'+[0,1,2,3].map((n)=>'<div class="pref-wall" data-wall="'+n+'"><img src="'+img(n)+'" alt=""><div><strong>'+['Lakeside','Aurora','Windmill dusk','Tropical cove'][n]+'</strong>'+(n===wall?'<span>Selected</span>':'')+'</div></div>').join('')+'</div>';
  const library=id==='wallpapers'?'<section class="pref-module pref-library"><h2>Rotation library</h2>'+walls+'<button class="pref-control">Add image</button></section>':'';
  const content=(pages[id]||pages.appearance).map(([name,rows])=>'<section class="pref-module"><h2>'+esc(name)+'</h2>'+rows.map(row).join('')+'</section>').join('');
  const preview=id==='appearance'?'<section class="pref-module pref-preview"><div class="pref-scene"><div class="pref-scene-caption">'+ico('image',17)+scenes[wall]+'</div><div><h2>Northstar</h2><p>Fabric · 1.21.4</p>'+btn('Play','play-filled','primary')+'</div></div><div class="pref-strip">'+[0,1,2,3].map(n=>'<button data-wall="'+n+'" title="'+scenes[n]+'" class="'+(wall===n?'chosen':'')+'"><img src="'+img(n)+'" alt=""></button>').join('')+'</div></section>':'';
  const heading='<header class="pref-heading"><div class="pref-caption">Settings &nbsp; / &nbsp; '+groups[which][0]+'</div><h1>'+esc(title)+'</h1></header>';
  const about=id==='about'?'<div class="pref-about"><img src="assets/vortex-swirl.png"><h2>VortexMC</h2></div>':'';
  const sectionName='<div class="pref-docktitle">'+ico(symbol[which],32)+'<h1>'+groups[which][0]+'</h1></div>';
  if(v==='B') return '<div class="pref pref-B"><aside class="pref-sidebar"><h2>Settings</h2>'+search+fullNav+'</aside><main class="pref-main">'+heading+'<div class="pref-content">'+about+content+preview+library+'</div></main></div>';
  if(v==='C') return '<div class="pref pref-C"><div class="pref-centerhead"><h1>Settings</h1>'+search+'</div><nav class="pref-dock">'+primaryNav+'</nav><main class="pref-main">'+tabs+'<div class="pref-content">'+about+library+preview+content+'</div></main></div>';
  return '<div class="pref pref-A"><header class="pref-top">'+heading+search+'</header><nav class="pref-nav">'+primaryNav+'</nav><main class="pref-main">'+tabs+'<div class="pref-content">'+about+content+preview+library+'</div></main></div>';
}
