const groups=[
 ['Launcher',{home:'Home',discover:'Discover',instances:'Instances',servers:'Servers',horizon:'Horizon',skins:'Skins & Capes',accounts:'Accounts',appearance:'Settings',trash:'Trash'}],
 ['Wardrobe',{savedskins:'My skins',catalog:'Skin catalog',capes:'Capes'}],
 ['Local server',{serverconsole:'Console',addons:'Add-ons',serverprefs:'Server settings',join:'Join info'}],
 ['Horizon',{hbuilds:'Managed builds',hinstances:'Horizon instances',hserver:'Local server',houtput:'Build output'}],
 ['Instance',{overview:'Overview',mods:'Mods',modinfo:'Mod information',versions:'Change version',packs:'Resource packs',shaders:'Shaders',worlds:'Worlds',savedservers:'Saved servers',shots:'Screenshots',backups:'Backups',diagnostics:'Diagnostics',instanceprefs:'Instance settings'}],
 ['Settings',{wallpapers:'Wallpapers',presets:'Presets',interface:'Interface',taborder:'Tab order & visibility',startup:'Home & startup',motion:'Motion',launcher:'Launcher',java:'Java',dlsettings:'Download settings',storage:'Storage',usage:'Disk usage',security:'Security & privacy',audit:'Audit log',updates:'Updates',about:'About'}],
 ['Quick access',{jump:'Quick Jump',downloads:'Downloads',notifications:'Notifications',accountmenu:'Account menu',refresh:'Refresh',picker:'Instance picker',logs:'Logs'}],
 ['Dialogs',{newinstance:'New instance',import:'Import instance',transfer:'Transfer world',review:'Review installation',blocked:'Launch warning',addserver:'Add server',createserver:'Create local server',addaccount:'Add account',offline:'Offline account',ely:'Ely.by sign-in',confirm:'Move to trash',close:'Close launcher'}]
];
const names=Object.assign({},...groups.map(g=>g[1])),ids=Object.keys(names),groupOf=id=>groups.findIndex(g=>Object.hasOwn(g[1],id));
const under={jump:'home',downloads:'discover',notifications:'home',accountmenu:'home',refresh:'home',picker:'home',logs:'overview',newinstance:'instances',import:'instances',transfer:'worlds',review:'discover',blocked:'home',addserver:'servers',createserver:'servers',addaccount:'accounts',offline:'accounts',ely:'accounts',confirm:'instances',close:'home'};
const styles={A:'Vista',B:'Console',C:'Orbit'}, vs=Object.keys(styles),descBy={
 home:['Large launch controls over the landscape, with recent instances in a wide shelf.','A launch desk on the left keeps the scene open on the right.','Play sits in the middle, with a compact carousel at the bottom.'],
 discover:['Browse a featured collection above a row of projects.','Filter, scan the results table and check one project side by side.','Search above a gallery of compact project tiles.'],
 instances:['A cover wall with a quick launch action on each instance.','A sortable inventory with a fixed action panel.','One selected cover takes center stage between neighboring instances.'],
 accounts:['Full-height portraits and a list of other profiles.','Account details and actions alongside a compact identity list.','A central identity selector with a single active profile.'],
 servers:['A landscape of saved destinations and a separate local hosting strip.','Two panes separate multiplayer connections from the local console.','Quick join sits between saved servers and hosting controls.'],
 horizon:['A vertical setup path beside the active setup panel.','Progress, setup tools and build output share one console.','A circular progress display anchors the setup controls.'],
 skins:['A large model with a filmstrip of looks at the bottom.','A locker, preview stage and control panel in three columns.','A central turntable with looks arranged around it.'],
 appearance:['Choose a category above the controls and a live scene preview.','A permanent category list next to the active settings.','A floating navigation dock above a centered set of controls.']
};
const byId=id=>document.getElementById(id);
let [initialPage,initialV,initialW,initialMode]=location.hash.slice(1).split('/');
let page=ids.includes(initialPage)?initialPage:'home',v=vs.includes(initialV)?initialV:'A',wall=[0,1,2,3].includes(+initialW)?+initialW:0,compare=initialMode==='compare'||initialPage==='',focusOn=initialMode==='focus',railOverride={},picks={},last='',toastTimer,selInst=0;
try{picks=JSON.parse(localStorage.getItem('vx-atlas-choices-1')||'{}')||{}}catch{}
const launchNav=id=>[,'skins','servers','horizon','instances','appearance'][groupOf(id)]||id;
function chrome(v,here){
 let active=launchNav(here),compact=railOverride[v]??(v!=='A');
 const navItem=([id,text,key])=>`<button class="railbtn ${active===id?'current':''}" data-go="${id}" title="${text}">${ico(key,23)}<span class="railtext">${text}</span></button>`;
 return `<header class="chrome"><button class="wordmark" data-go="home"><img src="assets/vortex-swirl.png" alt="">VortexMC</button>
 <button class="quick" data-go="jump">${ico('search',17)}Quick Jump… <kbd>Ctrl K</kbd></button>
 <div class="row">${iconBtn('plus','newinstance','New instance')+iconBtn('refresh-cw','refresh','Refresh',19)+iconBtn('download','downloads','Downloads',19)+iconBtn('bell','notifications','Notifications',20,'alert')}
 <button class="accountBtn" data-go="accountmenu">${avatar(0,24)} Pablo ${ico('chevron-down',16)}</button><div class="row caption">${iconBtn('minus','','Minimize',17)+iconBtn('square','','Maximize',14)+iconBtn('x','close','Close',18)}</div></div></header>
 <aside class="rail"><div class="rlabel">WORKSPACE</div>${nav.map(navItem).join('')}
 <div class="quicklist"><div class="rlabel">INSTANCES</div>${inst.slice(0,4).map((a,i)=>`<button data-instance="${i}" class="railbtn" title="${a[0]}">${cover(a[5],30)}<span class="railtext">${a[0]}</span></button>`).join('')}</div>
 <div class="stretch"></div>${navItem(['trash','Trash','trash'])+navItem(['appearance','Settings','settings'])}<button class="railbtn" data-rail="${v}" title="${compact?'Expand':'Collapse'} rail">${ico('panel-left',22)}<span class="railtext">Collapse</span></button></aside>
 <footer class="status"><div class="row first"><i class="live-dot"></i> SW &nbsp;·&nbsp; Low RAM</div><button data-go="logs" class="row">${ico('terminal',16)} Logs</button><button data-go="downloads" class="row">${ico('download',15)} Downloads</button></footer>`
}
function pageHtml(id,v){
 const group=groupOf(id);
 if(group===4)return detailPage(id,v);
 if(group===5||id==='appearance')return prefsPage(id,v);
 return mainPage(id,v);
}
function screen(id,v){
 const base=under[id]||id, compact=railOverride[v]??(v!=='A');
 return `<div class="screen v${v} ${compact?'compact':''} ${base==='home'?'ishome':''}" data-id="${id}" style="--scene:url(${img(wall)});--accent:${colors[wall]};--rgb:${rgb[wall]}">
 ${chrome(v,base)}<div class="workspace">${pageHtml(base,v)}${base!==id?sheetPage(id,v):''}</div></div>`
}
const tool=(id,icon,label,cl='',title='')=>`<button class="reviewBtn ${cl}" data-do="${id}" title="${title||label||id}" aria-label="${title||label||id}">${icon?ico(icon,17):''}${label||''}</button>`;
function header(){
 const i=ids.indexOf(page),is=picks[page]===v;
 byId('review').innerHTML=`<div class="tools">${tool('index','layout-grid','','bordered','Browse all pages (G)')}<button class="jumpName" data-do="index"><span>${names[page]}</span> ${ico('chevron-down',15)}</button>${tool('prev','chevron-left','','','Previous page (←)')}<span class="num">${i+1} / ${ids.length}</span>${tool('next','chevron-right','','','Next page (→)')}</div>
 <div class="modes">${vs.map(k=>`<button data-style="${k}" class="mode ${v===k?'active':''}" aria-pressed="${v===k}"><b>${k}</b>${styles[k]}${picks[page]===k?ico('check',14):''}</button>`).join('')}</div>
 <div class="tools"><button class="reviewBtn" data-do="wall" title="Change wallpaper (W)"><img class="wp-thumb" alt="${scenes[wall]}" src="${img(wall)}"> ${ico('chevron-down',14)}</button>
 ${tool('compare','panel-left','<span class="r-hide">Compare</span>',compare?'active':'','Compare all three (C)')+tool('focus','maximize','','m-hide','Focus view (F)')}<span class="toolrule"></span>
 ${tool('pick',is?'check':'star',(is?'Picked ':'Pick ')+v,'vote '+(is?'on':''),is?'Remove this pick':'Pick this layout (P)')+tool('picks','list','<span class="r-hide">Picks</span> '+Object.keys(picks).length,'bordered','Review or copy your choices')}</div>`;
 const a=vs.indexOf(v), group=groupOf(page);
 const info=descBy[page]||[null,descBy.skins,['The server identity, controls and active workspace stay together.','A fixed sidebar keeps server tools one click away.','Switch workspaces in a centered floating console.'],descBy.horizon,['A broad workspace with a single row of section links.','Compact instance controls and a technical layout.','A centered glass surface with rounded controls.'],descBy.appearance][group]||['Floating panels keep the scene in view.','A docked workspace keeps related actions close.','A centered task panel brings the next action into focus.'];
 byId('foot').innerHTML=`<div class="desc"><strong>${compare?'Compare layouts':v+' · '+styles[v]}</strong>${compare?'Select a preview to enlarge it. Pick a layout here, then use the arrows to change pages.':info[a]}</div><div class="foot-tools"><span>Mockup only</span><span><kbd>1</kbd> <kbd>2</kbd> <kbd>3</kbd> Layout</span><span><kbd>←</kbd> <kbd>→</kbd> Page</span><span><kbd>G</kbd> Browse</span></div>`
}
function sizeStage(){
 const stage=byId('stage'),w=stage.clientWidth,h=stage.clientHeight,fit=(w,h)=>Math.min(w/1920,h/1080);
 function fitBox(el,s){el.style.width=1920*s+'px';el.style.height=1080*s+'px';el.querySelector('.screen').style.transform='scale('+s+')'}
 if(!compare){fitBox(stage.querySelector('.previewbox'),fit(w-(focusOn?0:30),h-(focusOn?0:24)));return}
 const narrow=w<=580,small=narrow?fit(w-20,(h-145)/3):fit((w-68)/2.75,(h-128)/2);
 const board=stage.querySelector('.board');board.style.width=(narrow?1920*small:1920*small*2.75+20)+'px';
 stage.querySelectorAll('.previewbox').forEach((el,i)=>fitBox(el,(i===0&&!narrow?1.75:1)*small))
}
function render(){
 document.body.classList.toggle('focus',focusOn);header();
 const tile=k=>`<div class="option"><div class="option-meta"><span><b>${k} · ${styles[k]}</b></span>${tool('pick'+k,picks[page]===k?'check':'star',picks[page]===k?'Picked':'Pick '+k,'bordered')}</div><div class="previewbox ${picks[page]===k?'option-chosen':''}">${screen(page,k)}<button class="option-switch" data-switch="${k}" aria-label="Enlarge ${styles[k]}"></button></div></div>`;
 byId('stage').innerHTML=compare?`<div class="board">${tile(v)}<div class="boardrail">${vs.filter(k=>k!==v).map(tile).join('')}</div></div>`:`<div class="previewbox">${screen(page,v)}</div>${focusOn?tool('focus','x','Exit focus','', 'Exit focus (Esc)').replace('<button','<button id="unfocus"'):''}`;
 sizeStage();document.title=names[page]+' · '+styles[v]+' | VortexMC mockups';
 try{history.replaceState(null,'','#'+page+'/'+v+'/'+wall+(compare?'/compare':focusOn?'/focus':''))}catch{}
}
function dismiss(){byId('over').innerHTML=''}
function show(content,size=1140){byId('over').innerHTML=`<div class="modal" role="dialog" aria-modal="true" style="max-width:${size}px">${content}</div>`}
function notice(msg){let m=byId('message');clearTimeout(toastTimer);m.textContent=msg;m.classList.add('show');toastTimer=setTimeout(()=>m.classList.remove('show'),2100)}
function go(id){if(id==='back')id=last&&last!==page&&!under[last]?last:under[page]||'home';if(!ids.includes(id))return;last=page;page=id;dismiss();render()}
function mark(k,toggle=true){
 if(!k||toggle&&picks[page]===k)delete picks[page];else picks[page]=k;
 try{localStorage.setItem('vx-atlas-choices-1',JSON.stringify(picks))}catch{notice('Choices will last until this tab closes. Copy your picks before leaving.')}
 render()
}
function indexView(){
 const group=i=>`<section class="pagegroup"><h4>${groups[i][0]}</h4>${Object.entries(groups[i][1]).map(([id,t])=>`<button class="pageLink ${page===id?'on':''}" data-go="${id}"><span class="num">${String(ids.indexOf(id)+1).padStart(2,'0')}</span>${t} <i>${picks[id]||''}</i></button>`).join('')}</section>`;
 show(line('<h2>All pages</h2>',row('<input id="findpage" placeholder="Find a page…" aria-label="Find a page">',tool('dismiss','x','','','Close')))+`<p>${ids.length} views · Three layouts each. Choose any page to compare it. Your picks appear beside the page names.</p><div class="pagegroups">${[[0,1,3],[2,4],[5],[6,7]].map(gg=>'<div>'+gg.map(group).join('')+'</div>').join('')}</div>`,1240);
 const input=byId('findpage');input.focus();input.oninput=()=>{let q=input.value.toLowerCase();document.querySelectorAll('.pageLink').forEach(el=>{el.hidden=!(el.textContent+' '+el.parentNode.firstChild.textContent).toLowerCase().includes(q);el.style.display=el.hidden?'none':''});document.querySelectorAll('.pagegroup').forEach(el=>el.hidden=!el.querySelector('.pageLink:not([hidden])'))};
 input.onkeydown=e=>{if(e.key==='Enter')document.querySelector('.pageLink:not([hidden])')?.click()}
}
function wallView(){show(line('<h2>Wallpaper & accent</h2>',tool('dismiss','x','','','Close'))+'<p>Keep the same scene across all three layouts, or try a brighter one to check contrast.</p><div class="pagegroups">'+scenes.map((t,i)=>`<button class="wp-opt ${wall===i?'selected':''}" data-wall="${i}"><img src="${img(i)}" alt=""><b>${t}</b></button>`).join('')+'</div>',900)}
function pickText(){return 'VortexMC layout choices\n'+groups.map(([name,items])=>[name,Object.keys(items).filter(id=>picks[id]).map(id=>names[id]+' — '+picks[id]+' · '+styles[picks[id]]).join('\n')]).filter(a=>a[1]).map(a=>'\n'+a.join('\n')).join('\n')}
function picksView(){
 const keys=ids.filter(id=>picks[id]);
 show(line('<h2>Your picks</h2>',tool('dismiss','x','','','Close'))+`<p>${keys.length} of ${ids.length} selected. Choose as many as you like. Copy the list and paste it into our chat when you’re ready.</p>
 ${keys.length?'<div class="picks">'+keys.map(id=>`<div class="pick-line"><button data-page="${id}">${names[id]}</button>${vs.map(k=>`<button data-edit="${id}" data-k="${k}" class="reviewBtn ${picks[id]===k?'sel':''}">${k}</button>`).join('')}<button data-edit="${id}" data-k="" class="remove" title="Remove">${ico('x',15)}</button></div>`).join('')+'</div>':'<p>Use Pick A, Pick B or Pick C on any page to start your list.</p>'}
 <div class="between" style="margin-top:22px">${tool('index','layout-grid','Browse pages','bordered')}${keys.length?row(tool('download','download','Save list','bordered'),tool('copy','copy','Copy picks','vote')):''}</div>`,880)
}
function change(action){
 if(action==='dismiss'){dismiss();return}
 if(action==='index')return indexView();
 if(action==='wall')return wallView();
 if(action==='picks')return picksView();
 if(action==='copy'){const copyFallback=()=>{const t=document.createElement('textarea');t.value=pickText();document.querySelector('.modal').append(t);t.select();if(document.execCommand('copy')){t.remove();notice('Copied your picks')}else notice('Select and copy the list below')};if(navigator.clipboard)navigator.clipboard.writeText(pickText()).then(()=>notice('Copied your picks')).catch(copyFallback);else copyFallback();return}
 if(action==='download'){const a=document.createElement('a');a.download='VortexMC-picks.txt';a.href='data:text/plain;charset=utf-8,'+encodeURIComponent(pickText());a.click();return}
 if(action.startsWith('pick')){const k=action[4]||v;mark(k);notice(picks[page]?names[page]+' · '+styles[k]+' saved':'Pick removed');return}
 if(action==='prev'||action==='next')return go(ids[(ids.indexOf(page)+(action==='next'?1:-1)+ids.length)%ids.length]);
 if(action==='focus'){focusOn=!focusOn;compare=false;if(focusOn)notice('Press Esc to return to the review')}
 if(action==='compare'){compare=!compare;focusOn=false}
 render()
}
document.addEventListener('click',e=>{
 let el=e.target.closest('[data-do],[data-go],[data-switch],[data-style],[data-wall],[data-page],[data-edit],[data-rail],[data-instance],[data-look],[data-slide],[data-lib],[data-server]');
 if(!el){if(e.target===byId('over'))dismiss();return}
 const d=el.dataset;
 if(d.do)return change(d.do);if(d.go)return go(d.go);
 if(d.edit){let p=page;page=d.edit;mark(d.k,false);page=p;render();picksView();return}
 if(d.page){v=picks[d.page]||v;go(d.page);return}
 if(d.rail){railOverride[v]=!(railOverride[v]??(v!=='A'))}
 if(d.style)v=d.style;
 if(d.switch){v=d.switch;compare=false}
 if(d.wall!==undefined){wall=+d.wall;dismiss()}
 if(d.instance!==undefined){selInst=+d.instance;go('home');return}
 if(d.slide){selInst=(selInst+Number(d.slide)+4)%4}
 if(d.lib!==undefined)selInst=+d.lib;
 if(d.server!==undefined)serverChoice=+d.server;
 if(d.look!==undefined)look=+d.look;
 render()
});
document.addEventListener('keydown',e=>{
 if(e.key==='Escape'){if(byId('over').innerHTML)dismiss();else if(focusOn)change('focus');else if(compare)change('compare');else if(under[page])go('back');return}
 if(byId('over').innerHTML)return;
 if(e.ctrlKey||e.metaKey||e.altKey){if(e.key.toLowerCase()==='k'){e.preventDefault();go('jump')}return}
 const k=e.key.toLowerCase(),a=({arrowright:'next',arrowleft:'prev',g:'index',f:'focus',p:'pick',c:'compare',w:'wall'})[k];
 if(a){e.preventDefault();change(a)}
 if(['1','2','3','a','b','c'].includes(k)&&k!=='c'){v=vs[+k-1]||k.toUpperCase();render()}
});
window.addEventListener('resize',sizeStage);render()
