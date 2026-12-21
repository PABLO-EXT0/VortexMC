let look=0;
function mainPage(id,v){
 if(id==='home')return home(v);
 if(id==='instances')return library(v);
 if(id==='discover')return discover(v);
 if(id==='accounts')return accounts(v);
 if(id==='trash')return trash(v);
 if(groupOf(id)===1||id==='skins')return wardrobe(id,v);
 if(id==='servers')return servers(v);
 if(groupOf(id)===2)return localServer(id,v);
 if(id==='horizon'||groupOf(id)===3)return horizon(id,v);
}
const starmark=(s=26)=>`<svg width="${s}" height="${s}" viewBox="0 0 32 32" fill="currentColor"><path d="M16 0 19.8 12.2 32 16 19.8 19.8 16 32 12.2 19.8 0 16 12.2 12.2Z"/><path d="M4 4 14 12 12 14ZM28 28 18 20 20 18ZM4 28 12 18 14 20ZM28 4 20 14 18 12Z" opacity=".72"/></svg>`;
function wallControl(){return `<div class="wallbar glass">${iconBtn('chevron-left','','Previous scene',18).replace('<button','<button data-wall="'+((wall+3)%4)+'"')}<button class="row" data-do="wall">${ico('image',18)}${scenes[wall]}</button>${iconBtn('chevron-right','','Next scene',18).replace('<button','<button data-wall="'+((wall+1)%4)+'"')}</div>`}
function instCard(i,mode=''){
 const a=inst[i];
 return `<button data-instance="${i}" class="instCard ${mode}" style="--art:url(${img(a[5])})"><span class="ic-content"><span><strong>${a[0]}</strong><small>${a[1]} <i>·</i> ${a[2]}</small></span><span class="icPlay">${ico('play-filled',23)}</span></span><span class="ic-time">${a[3]}</span></button>`
}
const instLine=(i,go=true)=>`<button class="instLine" ${go?'data-instance="'+i+'"':'data-go="overview"'}>${cover(inst[i][5],58)}${pair(inst[i][0],inst[i][1]+' · '+inst[i][2])}<span class="stretch"></span><span class="muted">${inst[i][3]}</span>${ico('chevron-right',18)}</button>`;
const slidenav=()=>`<div class="slide-nav"><button data-slide="-1" title="Previous instance">${ico('chevron-left')}</button><button data-slide="1" title="Next instance">${ico('chevron-right')}</button></div>`;
function home(v){
 const n=selInst,a=inst[n],recent=inst.map((_,i)=>i).filter(i=>i!==n),now=`<button class="pickinst" data-go="picker">${a[0]} ${ico('chevron-down',30)}</button>`;
 const launch=`<div class="playrow"><div class="playSplit">${btn('Play','play-filled','primary large')}<button data-go="picker" title="Choose instance">${ico('chevron-down',23)}</button></div>${iconBtn('settings','instanceprefs','Instance settings',24,'glass')+iconBtn('folder-open','','Open folder',24,'glass')}</div>`;
 const meta=`<div class="playmeta">${ico('box',21)} ${a[1]} <b></b> ${a[2]}<i></i> ${ico('clock-3',20)} ${a[4]} played</div>`;
 const shelf=line('<h2>Recently played</h2>',btn('All instances '+ico('arrow-right',19),'','quiet','instances'));
 if(v==='A')return `<section class="ha">${wallControl()}<div class="homeCopy"><div class="homeKicker">${starmark(26)} LAST PLAYED &nbsp;·&nbsp; ${a[3]}</div><h1>${now}</h1>${meta}${launch}</div><div class="recentShelf">${shelf}<div class="shelfGrid">${recent.slice(0,4).map(i=>instCard(i)).join('')}</div></div></section>`
 if(v==='B')return `<section class="hb">${wallControl()}<div class="launchColumn glass">${line(cap('Active instance'),btn('Switch','chevrons-up-down','quiet small','picker'))}<div class="hidentity">${cover(a[5],88)}<div><h1>${a[0]}</h1><div class="muted">${a[1]} &nbsp; / &nbsp; Minecraft ${a[2]}</div></div></div>
 <div class="readouts">${[['Last played',a[3]],['Play time',a[4]],['Mods','58']].map(([l,m])=>`<div><small>${l}</small><b>${m}</b></div>`).join('')}</div>
 ${launch}<div class="hbList">${shelf}${recent.slice(0,4).map(i=>instLine(i)).join('')}</div>
 <div class="between hbfoot">${btn('New instance','plus','quiet','newinstance')}${btn('Import','folder-open','quiet','import')}</div></div>
 <div class="hbcue"><span>${String(wall+1).padStart(2,'0')}</span><div class="hbticks">${scenes.map((s,i)=>`<button class="${wall===i?'on':''}" data-wall="${i}" title="${s}"></button>`).join('')}</div><span>04</span></div></section>`
 return `<section class="hc">${wallControl()}<div class="hccenter"><div class="row hcmeta"><i></i>${starmark()}<i></i></div><h1>${now}</h1><div class="hcver">${a[1]} &nbsp; · &nbsp; Minecraft ${a[2]} &nbsp; · &nbsp; ${a[4]}</div>
 <div class="orbLaunch">${iconBtn('settings','instanceprefs','Instance settings',23,'glass')}<button class="playOrb" title="Play">${ico('play-filled',62)}<span>PLAY</span></button>${iconBtn('folder-open','','Open folder',23,'glass')}</div>
 <div class="row hc-last">${ico('clock-3',17)} Last played ${a[3]}</div></div>
 <div class="hcdock glass"><button class="orb-arrow" data-slide="-1">${ico('chevron-left',23)}</button>${inst.slice(0,4).map((b,i)=>`<button data-instance="${i}" class="dockgame ${i===n?'on':''}">${cover(b[5],70)}${pair(b[0],b[1]+' · '+b[2])}</button>`).join('')}<button class="orb-arrow" data-slide="1">${ico('chevron-right',23)}</button><button class="orb-arrow" title="All instances" data-go="instances">${ico('layout-grid',25)}</button></div></section>`
}

const title=(name,kicker,tools='',count='')=>`<header class="pgTitle"><div>${kicker?cap(kicker):''}<h1>${name}${count?'<small>'+count+'</small>':''}</h1></div>${tools}</header>`;
const section=(s,extra='')=>line('<h2>'+s+'</h2>',extra,'sectionTitle');
const paper=(s,c='')=>panel(s,'paper '+c);
function library(v){
 const actions=row(btn('Import','folder-open','','import'),btn('New instance','plus','primary','newinstance'));
 const filters=seg(['All','Fabric','Vanilla','NeoForge','Horizon','More '+ico('chevron-down',16)]);
 const tools=line(row(search('Find an instance…',350),filters),row(btn('Recently played','arrow-down-wide-narrow'),seg([ico('layout-grid',20),ico('list',20)],v==='B'?1:0)));
 let a=inst[selInst];
 const facts=`<div class="summaryStats">${[['Time played',a[4]],['Last opened',a[3]],['Minecraft',a[2]]].map(([l,x])=>pair(x,l)).join('')}</div>`;
 const titlebar=title('Instances','Library',actions,'6 installed');
 if(v==='A')return `<section class="mainPage libA">${titlebar}${tools}<div class="covers">${inst.map((_,i)=>instCard(i).replace('data-instance="'+i+'"','data-go="overview"')).join('')}</div></section>`
 if(v==='B')return `<section class="mainPage libB">${titlebar}${tools}<div class="libColumns">${panel(`<div class="invrow labels"><span>Instance</span><span>Loader</span><span>Version</span><span>Played</span><span>Last opened</span></div>${inst.map(([name,loader,ver,time,hrs,w],i)=>`<button class="invrow ${selInst===i?'on':''}" data-lib="${i}">${row(cover(w,57),'<b>'+name+'</b>')}<span>${loader}</span><span>${ver}</span><span>${hrs}</span><span>${time}</span>${ico('chevron-right')}</button>`).join('')}`,'invgrid')}
 ${panel(`<div class="libArt" style="background-image:url(${img(a[5])})"></div><div class="libMeta">${line('<h2>'+a[0]+'</h2>',tag(a[1]))}${facts}${row(btn('Play','play-filled','primary'),btn('Manage','sliders-horizontal','','overview'),iconBtn('folder-open','','Open folder'))}</div>`,'invPreview')}</div></section>`
 return `<section class="mainPage libC">${title('Instances','',row(search('Find an instance…',320),btn('All loaders '+ico('chevron-down',16)),actions))}<div class="coverflow">${[-1,0,1].map(delta=>{const i=(selInst+6+(selInst===0&&delta===-1?-3:delta))%6,b=inst[i];return `<button class="flowcard ${delta===0?'big':''}" data-lib="${i}" style="background-image:linear-gradient(0deg,#070e1dfa,transparent 80%), url(${img(b[5])})"><div>${tag(b[1]+' · '+b[2])}<h2>${b[0]}</h2><p>${b[4]} played &nbsp; · &nbsp; ${b[3]}</p></div></button>`}).join('')}</div>
 <div class="flowtools">${btn('Manage','settings','','overview')+btn('Play '+a[0],'play-filled','primary')+btn('Open folder','folder-open')}</div><div class="flowdots">${inst.map((a,i)=>`<button title="${a[0]}" data-lib="${i}" class="${i===selInst?'on':''}"></button>`).join('')}</div></section>`
}
const projects=[
 ['Sodium','CaffeineMC','Rendering','A faster rendering engine for smoother gameplay and higher frame rates.','118.2M'],
 ['Iris Shaders','Iris Team','Shaders','Load shader packs alongside Sodium and fine-tune lighting, shadows and water.','94.6M'],
 ['Fabric API','FabricMC','Library','Shared tools and hooks for mods built on Fabric.','232.5M'],
 ['Lithium','CaffeineMC','Performance','Optimizes game physics, chunk loading and mob behavior.','86.7M'],
 ['Mod Menu','Prospector','Utility','Browse and configure installed mods from the title screen.','70.4M'],
 ['Terralith','Stardust Labs','World gen','Explore new mountains, valleys and islands in over 85 biomes.','43.9M'],
 ['JourneyMap','TeamJM','Maps','Map your world as you travel and pin waypoints.','46.3M'],
 ['Indium','comp500','Rendering','Rendering API support for older versions of Sodium.','32.7M'],
 ['Complementary','EminGTR','Shaders','Adjustable lighting, atmosphere and color for your world.','45.8M'],
 ['Continuity','PepperCode1','Textures','Connected textures for glass and other blocks.','38.1M']
];
const projectCard=(i,compact=false)=>{
 const [t,who,what,summary,dl]=projects[i];
 return `<article class="project glass">${row(badge(i,compact?56:64),pair(t,'by '+who))}<p>${summary}</p>${line(row(ico('download',17),dl,'<span class="ptag">'+what+'</span>'),btn('Install','plus','small','review'))}</article>`
}
function discover(v){
 const target=`<button class="target glass" data-go="picker">${cover(0,39)}${pair('Northstar','Fabric 1.21.4')}${ico('chevron-down',17)}</button>`;
 const categories=seg(['Mods','Modpacks','Shaders','Resource packs','Data packs','Worlds','Horizon']);
 const f=btn('Filters','sliders-horizontal'),sort=btn('Downloads '+ico('chevron-down',16),'arrow-down-wide-narrow');
 const list=[0,1,2,3,4,5,6,9];
 const hero=`<section class="modhero" style="--art:url(${img(3)})"><div>${cap('Featured mod  /  World generation')}<h2>Terralith</h2><p>${projects[5][3]}</p>${row(btn('Install','plus','primary','review'),tag('Fabric 1.21.4'))}</div></section>`;
 if(v==='A')return `<section class="mainPage findA">${title('Discover','Modrinth',row(search('Search mods, shaders and packs…',440),f,target))}${line(categories,sort)}${hero}${section('Popular mods',btn('View all '+ico('arrow-right',18),'','quiet'))}<div class="projects">${list.slice(0,4).map(n=>projectCard(n)).join('')}</div></section>`
 if(v==='B')return `<section class="mainPage findB">${title('Discover','Browse content',row(search('Search projects…',535),btn('Search','search','primary'),target))}
 <div class="findColumns">${paper(section('Filters',btn('Reset','','quiet small'))+[['Type','Mods'],['Source','Modrinth'],['Loader','Fabric'],['Minecraft','1.21.4'],['Category','All categories']].map(([key,val])=>`<div class="selectLabel">${key}${btn(val+ico('chevron-down',17))}</div>`).join('')+row('<i class="checkSquare">'+ico('check',15)+'</i>','Compatible only'),'facet')}
 ${panel(line('<h3>Mods</h3>',sort,'resultTop')+list.map((i,j)=>`<div class="searchresult ${j===1?'on':''}">${row(badge(i,46),pair(projects[i][0],projects[i][1]))}<span>${projects[i][2]}</span>${row(ico('download',17),projects[i][4])}${btn('Install','plus','small','review')}</div>`).join(''),'results')}
 ${panel(`<div class="modcover"><div>${badge(1,90)}</div></div><div class="brief">${cap('Project details')}<h2>Iris Shaders</h2><span class="muted">by Iris Team</span><p>${projects[1][3]}</p>${row(tag('Fabric'),tag('1.21.4'))}<hr>${line('Source','Modrinth')+line('Downloads','94.6M')+btn('Review installation','download','primary','review')}</div>`,'proj-detail')}</div></section>`
 return `<section class="mainPage findC"><div class="discoverTop">${cap('Modrinth')}<h1>Discover</h1>${target}</div>
 <div class="searchOrb glass">${ico('search',25)}<span>Search mods, shaders and packs…</span>${iconBtn('sliders-horizontal','','Filters',22)}${btn('Search','','primary')}</div>${categories}
 <div class="projects">${list.map(n=>projectCard(n,true)).join('')}</div></section>`
}

const capeNames=['North Wind','Canyon','Signal','Sandstone','Overgrowth','Dusk','Daybreak','Lagoon'];
function cape(i,h){
 const [a,b,c]=[['#192739','#4c8eb5','#a0f4ff'],['#47271d','#af5e32','#ffc576'],['#381937','#9c4273','#f989bd'],['#55402e','#b09061','#ffdd8b'],['#193736','#468c6f','#aee48a'],['#272040','#705aac','#d5a5ff'],['#1c344f','#d4664a','#ffbd6f'],['#112f42','#2a948c','#72f2d3']][i];
 const art=['M4 3H6V6H8V8H6V11H4V8H2V6H4Z','M2 3H8V5H6V7H8V11H2V9H4V7H2Z','M2 5H4V7H6V5H8V8H6V10H4V8H2Z','M2 4H8V6H6V10H4V6H2Z'];
 return `<svg class="cape" height="${h}" viewBox="0 0 12 17"><path fill="${b}" d="M1 0H11L12 1V17H2L1 16Z"/><path fill="${a}" d="M1 0H11V16H1Z"/><path fill="${b}" d="M1 0H11V2H1ZM1 12H3V13H5V14H7V13H9V12H11V16H1ZM1 2H2V11H1ZM10 2H11V11H10Z"/><path fill="${c}" transform="translate(1 0)" d="${art[i%4]}"/><path fill="${c}" d="M1 14H3V15H1ZM9 14H11V15H9Z"/><path fill="#0005" d="M11 0L12 1V17L11 16Z"/></svg>`;
}
function wardrobe(id,v){
 const part=['skins','savedskins','catalog','capes'].indexOf(id),isCape=part===3,names=isCape?capeNames:skinNames;
 const tabs=seg(['Dressing room','My skins','Skin catalog','Capes'],part,['skins','savedskins','catalog','capes']);
 const header=title('Skins & Capes','Pablo',row(tabs,btn('Import PNG','upload','primary')));
 const count=part===0?(v==='C'?6:5):part===1?6:8;
 const tiles=(size,count,extra='')=>`<div class="looks ${extra}">${Array.from({length:count},(_,i)=>`<button data-look="${i}" class="look ${look===i?'on':''}">${isCape?cape(i,size*.72):figure(i,size)}<span>${names[i]}</span><i>${ico((i===0||i===3)?'heart-filled':'heart',16)}</i></button>`).join('')}</div>`;
 const model=(size)=>`<div class="modelStage">${isCape?cape(look,size*.75):figure(look,size)}<div class="baseOval"></div></div>`;
 const poses=seg(['Idle','Walk','Wave']),arms=seg(['Classic','Slim']), extras=part>=2?row(search('Search '+(isCape?'capes':'skins')+'…',255),btn('Popular '+ico('chevron-down',16))):tag(part?'Saved':'Active','check'),apply=btn(isCape?'Apply cape':'Apply skin','check','primary');
 const info=`<div class="wearIntro">${cap(isCape?'Selected cape':'Selected skin')}<h2>${names[look]}</h2><p>${isCape?'Cape catalog':'Classic arms  ·  64 × 64 px'}</p></div>`
 if(v==='A')return `<section class="mainPage dressA">${header}<div class="wideStage"><div class="wearLeft">${info}${row(apply,btn('Reset','rotate-cw'))}</div>${model(435)}<div class="wearRight">${!isCape?cap('Arm model')+arms:''}${cap('Pose')+poses}</div></div>
 ${line('<h2>'+['Recent looks','My skins','Skin catalog','Cape catalog'][part]+'</h2>',extras)}${tiles(154,count)}</section>`
 if(v==='B')return `<section class="mainPage dressB">${header}<div class="wardColumns">${paper(section(['Recent looks','My skins','Browse skins','Browse capes'][part],tag(count+' looks'))+search('Find a look…','100%')+tiles(152,Math.min(count,6))+(count>6?btn('Load more','arrow-down','quiet'):''),'wardInventory')}
 <div class="turntable">${model(575)}${row(iconBtn('rotate-cw','','Rotate'),poses,iconBtn('refresh-cw','','Reset'))}</div>
 ${paper(info+(!isCape?cap('Arm model')+arms:'')+cap('Account')+row(avatar(0,49),pair('Pablo','Microsoft'))+row(apply,btn('Reset','rotate-cw')),'wardEdit vertical')}</div></section>`
 const choices=Array.from({length:Math.min(count,6)},(_,i)=>{
 const right=i>2, top=right?i-3:i;
 return `<button data-look="${i}" class="orb-look ${right?'right':'left'} ${look===i?'on':''}" style="top:${top*159+12}px;--gap:${top===1?145:73}px"><span>${isCape?cape(i,73):avatar(i,62)}</span><b>${names[i]}</b></button>`
 }).join('');
 return `<section class="mainPage dressC">${header}<div class="orbitWard">${choices}${model(427)}</div>
 <div class="orbit-actions glass">${pair(names[look],isCape?'Cape catalog':'64 × 64 px')+(!isCape?arms+poses:search('Search capes…',300))+iconBtn('rotate-cw','','Reset')+apply}</div>${part>=2?btn('Load more','arrow-down','quiet small'):''}</section>`


}
function accounts(v){
 const names=['Pablo','River','Ember'],kinds=['Microsoft','Offline','Ely.by'],skin=[0,1,3],add=btn('Add account','plus','primary','addaccount');
 const heading=title('Accounts','Identity',add,'3 profiles');
 const hero=(n,h)=>`<div class="accountFigure">${figure(skin[n],h)}<div class="baseOval"></div></div>`;
 const profile=(i)=>`<div class="profileText">${tag(i?'Available':'Active',i?'user-round':'check')}<h2>${names[i]}</h2><p>${kinds[i]} &nbsp;·&nbsp; ${skinNames[skin[i]]}</p></div>`;
 const acts=row(btn('Change skin','shirt','primary','skins'),btn('Sign out','unplug'));
 const person=(n)=>`<div class="accountRow">${avatar(skin[n],64)}${pair(names[n],kinds[n])}<div class="stretch"></div>${n?btn('Use account','user-round'):tag('Active','check')}${iconBtn('ellipsis','','More')}</div>`;
 if(v==='A')return `<section class="mainPage acctA">${heading}<div class="accountSpread">${hero(0,550)}<div>${profile(0)}${acts}</div></div>${section('Other profiles')}<div class="commonGrid">${[1,2].map(n=>panel(person(n))).join('')}</div></section>`
 if(v==='B')return `<section class="mainPage acctB">${heading}<div class="accountdesk">${paper(section('Profiles',tag('3'))+person(0)+person(1)+person(2)+btn('Add another account','plus','quiet','addaccount'),'profileList')}
 ${paper(`<div class="acctData">${profile(0)}${line('Account type','Microsoft','lineitem')+line('Current skin','Midnight','lineitem')+line('Model','Classic','lineitem')}${acts}</div>`+hero(0,450),'profileDetail')}</div></section>`
 return `<section class="mainPage acctC">${title('Accounts','')}<div class="profiles">${[1,0,2].map(i=>`<div class="acslot ${i?'':'main'}">${hero(i,i?285:395)}${profile(i)}${i?btn('Use account','user-round'):btn('Change skin','shirt','primary','skins')}</div>`).join('')}</div>${row(add,btn('Manage','settings','','accountmenu'))}</section>`
}
function trash(v){
 const entries=[['Test Build','Instance','2.1 GB','Today',2],['Old Harbor','World','264 MB','Yesterday',3],['Aurora study','Screenshot','3.8 MB','3 days ago',1],['Lakeside copy','Backup','528 MB','5 days ago',0]];
 const tools=row(btn('Settings','settings','','storage'),btn('Empty trash','trash','danger'));
 const controls=row(btn('Restore','rotate-cw','small'),btn('Delete','trash','danger small'));
 const items=entries.map(([name,type,size,when,i])=>`<div class="binitem">${cover(i,62)}${pair(name,type)}<span>${size}</span><span class="muted">${when}</span>${controls}</div>`);
 const meta=`<div class="binmeta">${ico('trash',44)}<h2>2.9 GB</h2><p>4 deleted items</p>${bar(32)}${line('Retention','30 days')}</div>`;
 const heading=title('Trash','Storage',tools);
 if(v==='C')return `<section class="mainPage binC">${title('Trash','',row(search('Search deleted entries…'),tools))}<div class="commonGrid">${entries.map(([name,type,size,when,i])=>panel(`<div class="bincard">${cover(i,120)}<div>${cap(type)}<h2>${name}</h2><p>${size} &nbsp; · &nbsp; ${when}</p>${controls}</div></div>`)).join('')}</div></section>`
 return `<section class="mainPage bin${v}">${heading}<div class="binlayout">${v==='A'?paper(meta):''}${paper(line(search('Search deleted entries…',430),v==='A'?btn('Newest first','arrow-down-wide-narrow'):tag('4 deleted items · 2.9 GB'),'binhead')+items.join(''))}</div></section>`
}

const hosts=[['Pine Valley','play.pine.example','14 / 40','24 ms',0],['Highland SMP','highland.example','7 / 24','36 ms',2],['Reef Network','reef.example','128 / 500','48 ms',3],['Icebound','icebound.example','3 / 16','82 ms',1]];
let serverChoice=0;
function ping(i){return `<span class="ping">${ico('wifi',18)}${hosts[i][3]}</span>`}
function hostLine(i){const [t,sub,p,lat,w]=hosts[i];return `<button data-server="${i}" class="hostLine ${i===serverChoice?'selected':''}">${row(cover(w,58),pair(t,sub))}${row(ico('users-round',18),p)}${ping(i)}${ico('chevron-right',18)}</button>`}
function hostCard(i){const [t,sub,p,lat,w]=hosts[i];return `<button data-server="${i}" class="hostCard ${i===serverChoice?'selected':''}" style="--art:url(${img(w)})"><div>${ping(i)}<h2>${t}</h2><p>${sub}</p>${line(row(ico('users-round',18),p),ico(i===serverChoice?'circle-check':'arrow-right',24))}</div></button>`}
const terminal=(short=false,build=false)=>{
 const msgs=build?['Found Java 21 in the managed runtime folder','Verified Minecraft 1.21.4','Resolved Horizon build 184','Preparing Polar Night','Checked 86 library files','Assets are up to date','Generated the launch profile','Preparation complete. Ready to launch.']:['Starting Minecraft server on port 25565','Loading libraries for Paper 1.21.4','Preparing level “Pine Valley”','Preparing spawn area · 100%','Done (3.15s)! Type “help” for help.','River joined the game','Pablo joined the game','Saved the game','Ember joined the game','Saved the game'];
 return `<div class="terminalView">${msgs.slice(short?-4:0).map((text,i)=>`<div><time>19:${23+i}:12</time><strong>INFO</strong><span>${text}</span></div>`).join('')}</div>`
};
function servers(v){
 const all=hosts.map((_,i)=>hostLine(i)).join(''),s=hosts[serverChoice],start=btn('Join server','play-filled','primary'),select=btn('Northstar '+ico('chevron-down',17),'box','','picker'),add=btn('Add server','plus','','addserver'),create=btn('Create local server','plus','primary','createserver'),manage=btn('Manage','settings','','serverconsole'),presets=seg(['Vanilla','Fabric','Paper'],2,['createserver','createserver','createserver']);
 const active=row('<i class="live-dot"></i>',pair('Cedar Lodge','Paper 1.21.4 · 3 / 20 players'));
 const quick=`<div class="hostjoin">${pair('Quick join',s[0]+' · 1.21.4')}<div class="stretch"></div>${select}${start}</div>`;
 const titlebar=title('Servers','Multiplayer',row(btn('Ping again','refresh-cw','quiet'),add));
 if(v==='A')return `<section class="mainPage srvA">${titlebar}<div class="hostCards">${hosts.map((_,i)=>hostCard(i)).join('')}</div>${panel(quick,'joinStrip')}<div class="commonGrid">
 ${paper(section('Hosted here',tag('Running'))+line(active,manage,'localActive')+terminal(true))}${paper(section('Host your own server')+'<p class="muted">Choose a preset to start a local server on this computer.</p>'+presets+create,'hostStart')}</div></section>`
 if(v==='B')return `<section class="mainPage srvB">${titlebar}<div class="serverdesk">${paper(section('Saved servers',tag('4 online'))+search('Find a server…','100%')+all+quick,'savedList')}<div class="vertical">${paper(section('Local server',manage)+line(active,tag('Running'))+terminal(true)+row(btn('Console','terminal','','serverconsole'),btn('Add-ons','boxes','','addons'),btn('Join info','network','','join')),'hostControl')}${paper(section('Host your own server')+line(presets,create),'hostNew')}</div></div></section>`
 return `<section class="mainPage srvC">${title('Servers','',row(btn('Ping again','refresh-cw'),add))}<div class="servertriptych">
 ${paper(section('Saved servers')+all,'savedList')}<div class="serverSpot" style="--art:url(${img(s[4])})"><div>${ping(serverChoice)}<h2>${s[0]}</h2><p>${s[2]} players &nbsp; · &nbsp; 1.21.4</p>${row(select,start)}</div></div><div class="vertical">${paper(section('Hosted here')+active+row(manage,btn('Join info','network','','join')),'vertical')}${paper(section('Host your own server')+presets+create,'vertical')}</div></div></section>`
}
const serverNav=[['serverconsole','Console','terminal'],['addons','Add-ons','boxes'],['serverprefs','Settings','settings'],['join','Join info','network']];
function localServer(id,v){
 const heading=title('Cedar Lodge','Local server / Paper 1.21.4',row(btn('All servers','arrow-left','','servers'),btn('Stop','square','danger'),btn('Force stop','power','quiet danger')));
 const tabs=seg(serverNav.map(x=>row(ico(x[2],18),x[1])),serverNav.findIndex(x=>x[0]===id),serverNav.map(x=>x[0]));
 const metrics=[['Status','Running'],['Players','3 / 20'],['Uptime','2h 19m'],['Memory','2.1 / 4 GB'],['Port','25565']];const stats=metrics.map(([l,t])=>pair(t,l)).join('');
 let body='';
 if(id==='serverconsole')body=section('Console',btn('Clear','x','small'))+terminal()+row(search('Send a command…','100%').replace(ico('search',21),ico('terminal',21)),btn('Send','arrow-right','primary'));
 if(id==='addons')body=section('Add-ons',row(search('Search plugins…',315),btn('Add plugin','plus','primary')))+['WorldEdit','LuckPerms','EssentialsX','CoreProtect'].map((t,i)=>line(row(badge([5,1,6,9][i],48),pair(t,['7.3.12','5.4.15','2.21.0','23.0'][i]+' · Paper')),row(tag('Enabled','check'),btn('Disable','','small'),iconBtn('ellipsis','','More')),'lineitem')).join('');
 if(id==='serverprefs')body=section('Server configuration',tag('Stop server to edit','lock-keyhole'))+`<div class="commonGrid">${[['Port','25565'],['Memory (MB)','4096'],['Message of the day','Welcome to Cedar Lodge'],['Player limit','20']].map(([k,t])=>`<div class="sField">${k}<div>${t}</div></div>`).join('')}</div>`+line('Offline mode',tag('Off'),'lineitem')+line(row(ico('shield-check-bold',21),'Minecraft EULA accepted'),btn('Save settings','save'),'lineitem');
 if(id==='join')body=section('Connect to Cedar Lodge',tag('Running','check'))+`<p class="muted">In Minecraft, choose Multiplayer, then Add Server. Paste the address for the device you’re using.</p>`+[['This computer','localhost:25565'],['Same network','192.168.1.24:25565']].map(([l,s])=>`<div class="addr">${cap(l)}${line('<h2>'+s+'</h2>',btn('Copy','copy','primary'))}</div>`).join('');
 if(v==='B')return `<section class="mainPage svdetail">${heading}<div class="serverWork">${paper(serverNav.map(([key,t,icon])=>btn(t,icon,id===key?'primary':'quiet',key)).join('')+'<hr>'+metrics.map(([l,t])=>line('<span class="muted">'+l+'</span>','<b>'+t+'</b>')).join(''),'vertical sidebarWork')}${paper(body,'svcontent')}</div></section>`
 return `<section class="mainPage svdetail">${heading}${v==='A'?line(tabs,'<div class="srvStats">'+stats+'</div>'):tabs}${paper(body,'svcontent')}${v==='C'?'<div class="srvStats">'+stats+'</div>':''}</section>`
}
const hzNav=[['hbuilds','Managed builds','box'],['hinstances','Horizon instances','boxes'],['hserver','Local server','server'],['houtput','Build output','terminal']];
function horizon(id,v){
 const idx=hzNav.findIndex(x=>x[0]===id), ready=tag('3 of 4 complete','circle-check'),next=btn('Open instance','arrow-right','primary','overview'),check=btn('Check for new build','refresh-cw'),labels=['Prerequisites','Base build','Attach instance','Launch'],details=['Account and tools ready','Nightly 184 · 1.21.4','Polar Night is prepared','Open Polar Night to verify the build.'];
 const steps=labels.map((t,i)=>`<div class="hzstep ${i===3?'current':''}"><span>${i<3?ico('check',22):'04'}</span>${pair(t,details[i])}</div>`).join('');
 const tabs=seg(hzNav.map(x=>x[1]),idx,hzNav.map(x=>x[0]));
 let body='';
 if(idx===-1)body=section('Ready to launch',tag('Nightly 184','check'))+'<div class="hzHero">'+row(cover(1,79),pair('Polar Night','Horizon  ·  Minecraft 1.21.4'))+'<div class="stretch"></div>'+btn('Manage','settings','','instanceprefs')+'</div>'+line(row(ico('circle-check',19),'Runtime installed'),'<span class="muted">Java 21</span>','lineitem')+line(row(ico('circle-check',19),'Game prepared'),'<span class="muted">Build 184</span>','lineitem');
 if(idx===0)body=section('Managed builds',btn('Install build','download','small'))+['184','179','171'].map((n,i)=>line(row(ico('box',26),pair('Nightly '+n,'Minecraft 1.21.'+(i===2?'1':'4'))),i?btn('Remove','trash','quiet small'):tag('In use','check'),'lineitem')).join('');
 if(idx===1)body=section('Horizon instances',btn('Open library','arrow-right','small','instances'))+line(row(cover(1),pair('Polar Night','1.21.4 · Nightly 184')),row(tag('Ready'),btn('Open','arrow-right','small','overview')),'lineitem')+line(row(cover(2),pair('Sunrise Test','1.21.1 · No build selected')),tag('Needs build'),'lineitem');
 if(idx===2)body=section('Local server',tag('Stopped'))+line(row(ico('server',32),pair('Horizon server','Minecraft 1.21.4 · Nightly 184')),btn('Console','terminal','small','serverconsole'),'lineitem')+line(pair('Port 25566','4096 MB allocated'),row(btn('Settings','settings','small','serverprefs'),btn('Start','play-filled','primary small')),'lineitem');
 if(idx===3)body=section('Build output',tag('Ready'))+terminal(true,true);
 const usage=`<div class="hzusage">${line(row(ico('hard-drive',20),'Horizon · 3.8 GB'),'<span class="muted">74 GB free</span>')}${bar(18)}</div>`;
 const intro=`<div class="hzintro">${cap('Minecraft 1.21.4')}<h1>Horizon</h1><p>Polar Night is ready for its first launch.</p>${row(next,check)}</div>`;
 if(v==='A')return `<section class="mainPage hzA">${intro}<div class="hzbase">${paper(section('Setup',ready)+steps,'hzsteps')}<div class="vertical">${tabs}${paper(body+usage,'hzbody')}</div></div></section>`
 if(v==='B')return `<section class="mainPage hzB">${title('Horizon','Runtime / Polar Night',row(ready,check,next))}${panel(steps,'hzsteps')}<div class="hzwork">${paper(hzNav.map(([key,t,icon],i)=>btn(t,icon,idx===i?'primary':'quiet',key)).join('')+usage,'vertical sidebarWork')+paper(body,'hzbody')+paper(section(idx===3?'Active instance':'Build output')+(idx===3?instLine(3):terminal(true,true))+btn(idx===3?'Open instance':'View output','arrow-right','small',idx===3?'overview':'houtput'),'hzside')}</div></section>`
 return `<section class="mainPage hzC"><div class="hzFocus"><div class="hzring"><div><b>3 <small>/ 4</small></b>${cap('Steps ready')}</div></div>${intro}</div><div class="hzsteps">${steps}</div>${tabs}${paper(body,'hzbody')}</section>`
}

