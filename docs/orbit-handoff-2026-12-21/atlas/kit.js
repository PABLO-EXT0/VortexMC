const scenes=['Lakeside','Aurora','Windmill dusk','Tropical cove'],img=n=>'assets/'+['lakeside','aurora','windmill-dusk','tropical-cove'][n%4]+'.webp';
const colors=['#9fccff','#69ebc2','#ffd58a','#6ce5fa'], rgb=['159,204,255','105,235,194','255,213,138','108,229,250'];
const inst=[['Northstar','Fabric','1.21.4','12 min ago','84h 12m',0],['Meadowcraft','Vanilla','1.21.5','Yesterday','36h 40m',2],['Wild Isles','NeoForge','1.21.1','2 days ago','22h 09m',3],['Polar Night','Horizon','1.21.4','4 days ago','17h 28m',1],['Evergreen','Quilt','1.20.1','Last week','8h 21m',0],['Sunrise','Forge','1.20.1','2 weeks ago','4h 08m',2]];
const nav=[['home','Home','house'],['discover','Discover','compass'],['instances','Instances','boxes'],['servers','Servers','server'],['horizon','Horizon','sun'],['skins','Skins & Capes','shirt'],['accounts','Accounts','users-round']];
const skinNames=['Midnight','Trailblazer','Glacier','Copper','Birch','Raven','Nightfall','Diver'];
const playerNames=['Pablo','River','Ember'];
function ico(key,size=20){
 const s=icons[key]||icons[({home:'house','more-horizontal':'ellipsis','user':'user-round','users':'users-round',grid:'layout-grid',layers:'boxes','alert-triangle':'triangle-exclamation-point','check-circle':'circle-check',trash2:'trash',filter:'list-filter',globe2:'globe'})[key]]||icons.box;
 return s.replace('<svg ',`<svg aria-hidden="true" width="${size}" height="${size}" style="flex:none" `);
}
function btn(label='',icon='',type='',to=''){return `<button type="button" class="btn ${type}" ${to?'data-go="'+to+'"':''}>${icon?ico(icon, type.includes('small')?17:20):''}${label}</button>`}
function iconBtn(key,go,title='',size=21,extra=''){return `<button class="icbtn ${extra}" title="${title}" aria-label="${title}" ${go?'data-go="'+go+'"':''}>${ico(key,size)}</button>`}
function cap(t){return `<div class="eyebrow">${t}</div>`}
function cover(n,s=52){return `<img class="cover" width="${s}" height="${s}" src="${img(n)}" alt="">`}
function tag(t,i=''){return `<span class="tag">${i?ico(i,16):''}${t}</span>`}
function pair(a,b){return `<div class="pair"><b>${a}</b><span>${b}</span></div>`}
function seg(arr,active=0,links=[]){return `<div class="seg">${arr.map((t,i)=>`<button class="${i===active?'on':''}" ${links[i]?'data-go="'+links[i]+'"':''}>${t}</button>`).join('')}</div>`}
function line(a,b,c=''){if(!String(a).includes('<'))a='<span>'+a+'</span>';if(!String(b).includes('<'))b='<span>'+b+'</span>';return `<div class="between ${c}">${a}${b}</div>`}
function row(...args){return `<div class="row">${args.join('')}</div>`}
function panel(s,c=''){return `<div class="glass ${c}">${s}</div>`}
function search(t,w=340){return `<div class="finder" style="width:${typeof w==='number'?w+'px':w}">${ico('search',21)}${t}</div>`}
function bar(n=40){return `<div class="progressbar"><i style="width:${n}%"></i></div>`}
function badge(n=0,size=54){
 let c=['#70ed86','#b29bff','#e7c894','#fd785c','#62ccf9','#81ca61','#ebbe73','#80ccea','#ffc876','#78ecd6'][n%10];
 let art=[
 '<path fill="#7af99c" d="M7 2H17L21 6 17 10H7L5 12 3 10V6ZM17 22H7L3 18 7 14H17L19 12 21 14V18Z"/><path fill="#25996d" d="M4 13L7 10H17L20 11 17 14H7Z"/>',
 '<path fill="#d0a6ff" d="M1 12 7 6H17L23 12 17 18H7Z"/><path fill="#6038a1" d="M12 5 19 12 12 19 5 12Z"/><path fill="#85edff" d="M12 8 16 12 12 16 8 12Z"/><path fill="white" d="M13 8h3v3h-3z"/>',
 '<path fill="#e1d1b3" d="M2 14 13 3H20V10L9 21H2Z"/><path fill="#9d805f" d="M2 14H9V21H2ZM9 14 20 3V10L9 21Z"/><path stroke="#705646" d="M4 16h3v3H4ZM12 5l6 6M6 11l6 6"/>',
 '<path fill="#ffb170" d="M6 3H14V13H21L15 21H6Z"/><path fill="#fc5848" d="M6 6H11V17H18L15 21H6Z"/>',
 '<g fill="#86d5fa"><path d="M3 3h8v8H3zm10 0h8v8h-8zM3 13h8v8H3z"/></g><path fill="#dae9f4" d="M13 13h8v8h-8z"/>',
 '<path fill="#73624f" d="M2 11H22V19H19V21H5V19H2Z"/><path fill="#81d864" d="M2 9H5V6H8V3H15V6H18V9H22V13H17V16H13V12H9V14H2Z"/><path fill="#e0fcb6" d="M6 7H12V5H16V9H6Z"/>',
 '<path fill="#eacb8b" d="M2 6 8 3 16 6 22 3V18L16 21 8 18 2 21Z"/><path fill="#af8554" d="M8 3 16 6V21L8 18Z"/><path fill="#dd483d" d="M9 10 12 8 15 10V13L12 17 9 13Z"/>',
 '<path fill="#bfe7ff" d="M3 3H21V8H15V16H21V21H3V16H9V8H3Z"/><path fill="#4a8cc7" d="M9 8H15V16H9Z"/>',
 '<circle cx="12" cy="12" r="8" fill="#ffcf78"/><path fill="#e98636" d="M2 11H22V15H2ZM5 17H19V19H5Z"/><path stroke="#fff9cd" stroke-width="2" d="M1 14h22"/>',
 '<path stroke="#85ffe3" stroke-width="3" fill="none" d="M12 3H3V12M12 21H21V12M8 16l8-8"/>'
 ][n%10];
 return `<svg class="badge-art" width="${size}" height="${size}" viewBox="0 0 24 24" style="flex:none;border-radius:22%;background:color-mix(in srgb,${c} 22%,#080d17);box-shadow:inset 0 0 0 1px #ffffff20">${art}</svg>`;
}
// Small pixel-art portraits for the wardrobe. All coordinates use the 8px head grid.
function figure(n=0,h=240,face=false){
 const [hair,glint,coat,trim,legs,skin,eye]=[
 ['#16191d','#323438','#242831','#585d68','#161922','#0f1215','#f5faf7'],
 ['#5b3325','#905638','#375742','#9cca78','#383634','#edac79','#24533a'],
 ['#b2ddeb','#ebf6f7','#407093','#8aebfc','#233850','#deb49d','#398ac8'],
 ['#8d3321','#de6228','#a44227','#ffb768','#443138','#faced1','#264441'],
 ['#bc8d48','#ffda7c','#dbd6bc','#fff2c2','#5a4435','#efb88e','#5c7336'],
 ['#271d34','#573655','#32284b','#bb8ae0','#221f36','#b87d67','#6a3678'],
 ['#16193b','#333c6e','#253554','#7f9df0','#171c30','#996750','#22263b'],
 ['#113d42','#267072','#266b6c','#6ce6d9','#103343','#efb774','#1a3945']
 ][n%8];
 let rect=(x,y,w,h,c)=>`<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${c}"/>`;
 let r=rect,dark='#0004',shine='#fff2';
 function cube(x,y,w,b,z,c,front,side=''){
  return `<g transform="translate(${x} ${y})"> <g transform="matrix(1 .10 -.42 .34 0 0)">${r(0,0,w,z,c)+r(0,0,w,z,shine)}</g><g transform="matrix(.42 -.34 0 1 ${w-z*.42} ${w*.1+z*.34})">${r(0,0,z,b,c)+side+r(0,0,z,b,'#0005')}</g><g transform="matrix(1 .1 0 1 ${-z*.42} ${z*.34})">${r(0,0,w,b,c)+front}</g></g>`;
 }
 const head=r(0,2,8,6,skin)+r(0,0,8,3,hair)+r(0,1,1,4,hair)+r(7,2,1,4,hair)+r(0,0,3,1,glint)+r(4,1,2,1,glint)+r(2,2,1,2,hair)+r(5,2,2,1,hair)+r(1,4,2,1,'#faf6e9')+r(5,4,2,1,'#faf6e9')+r(2,4,1,1,eye)+r(5,4,1,1,eye)+r(3,5,2,1,dark)+r(1,6,6,2,n===0?hair:'#0001')+(n===0?r(-.2,2,8.5,1,glint):n%3===1?r(0,1,8,1,trim)+r(5,0,1,2,trim):r(0,0,8,1,glint));
 if(face)return `<svg width="${h}" height="${h}" class="vxavatar" viewBox="0 0 8 8">${r(0,0,8,8,hair)+head}</svg>`;
 if(!n)return `<img alt="Midnight" class="mannequin" src="assets/player.png" style="height:${h}px">`;
 const foot=r(0,0,4,2,dark)+r(0,7,4,1,dark)+r(0,9,4,3,hair)+r(0,10,4,1,glint)+r(0,11,4,1,dark)+r(0,3,1,4,shine);
 const sleeve=r(0,0,4,1,shine)+r(0,2,4,1,trim)+r(0,7,4,1,trim)+r(0,8,4,1,dark)+r(0,9,4,3,skin)+r(0,11,4,1,'#0001');
 const body=r(2,0,4,2,trim)+r(3,1,2,4,legs)+r(3,4,1,6,shine)+r(0,7,2,2,dark)+r(6,7,2,2,dark)+r(0,10,8,2,legs)+r(3,10,2,1,trim)+r(0,1,1,9,dark)+r(7,1,1,9,dark)+r(4,2,1,1,trim)+r(4,5,1,1,trim);
 return `<svg class="mannequin" height="${h}" viewBox="-4 -1 22 37">${cube(8,20.8,4,12,4,legs,foot,r(0,9,4,3,hair))+cube(4,20.4,4,12,4,legs,foot)+cube(0,8,4,12,4,coat,sleeve)+cube(4,8.4,8,12,4,coat,body)+cube(12,9.2,4,12,4,coat,sleeve,r(0,2,4,1,trim)+r(0,7,4,1,trim)+r(0,9,4,3,skin))+cube(4.3,0,8,8,8,hair,head,r(1,5,2,2,skin)+r(0,1,5,1,glint)+r(5,3,2,1,glint))}</svg>`
}
const avatar=(n=0,s=34)=>figure(n,s,true);

