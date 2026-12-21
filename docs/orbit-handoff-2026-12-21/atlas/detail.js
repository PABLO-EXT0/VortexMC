function detailPage(id,v) {
  const pages=[['overview','Overview'],['mods','Mods'],['packs','Resource packs'],['shaders','Shaders'],['worlds','Worlds'],['savedservers','Saved servers'],['shots','Screenshots'],['backups','Backups'],['diagnostics','Diagnostics'],['instanceprefs','Settings']];
  const mods=[['Sodium','0.6.13','Rendering'],['Iris Shaders','1.8.8','Shader support'],['Fabric API','0.119.2','Dependency'],['Lithium','0.15.0','Optimization'],['Mod Menu','13.0.3','Interface'],['Terralith','2.5.8','World generation'],['JourneyMap','6.0.0','Mapping'],['Indium','1.0.36','Rendering'],['Complementary','5.4','Shader pack'],['Continuity','3.0.0','Connected textures']];
  const titles={...Object.fromEntries(pages),modinfo:'Mod information',versions:'Change version'};
  if(!titles[id]) id='overview';
  const link=(key,label)=>'<button class="detail-link'+(id===key?' detail-active':'')+'" data-go="'+key+'">'+(label||titles[key])+'</button>';
  const action=(label,key)=>'<button class="detail-action"'+(key?' data-go="'+key+'"':'')+'>'+label+'</button>';
  const actions=(...a)=>'<div class="detail-actions">'+a.join('')+'</div>';
  const panel=(title,body)=>'<section class="detail-panel"><h2>'+title+'</h2>'+body+'</section>';
  const rows=(items)=>items.map(([a,b])=>'<div class="detail-pair"><span>'+a+'</span><strong>'+b+'</strong></div>').join('');
  const nav=pages.map(([k,t])=>link(k,t)).join('');
  const conflict='<div class="detail-warning"><strong>Mod conflict</strong><p>Indium conflicts with Sodium 0.6.13. Sodium includes the rendering features provided by Indium.</p>'+actions(action('Disable Indium'),action('Diagnostics','diagnostics'))+'</div>';
  const modrow=(m,n)=>'<div class="detail-mod">'+badge(n,48)+'<div><strong>'+m[0]+'</strong><p>'+m[1]+' · '+m[2]+'</p></div><span class="detail-on" title="Enabled"><i></i></span></div>';
  const list=(indices)=>indices.map(n=>'<button class="detail-item" data-go="modinfo">'+modrow(mods[n],n)+'</button>').join('');
  const fields=(items)=>'<div class="detail-fields">'+items.map(([k,x])=>'<div><label>'+k+'</label><div class="detail-field">'+x+'</div></div>').join('')+'</div>';
  let body='';
  if(id==='overview'){
    body='<div class="detail-cover" style="background-image:linear-gradient(90deg,rgba(8,15,24,.88),rgba(8,15,24,.12)),url('+img(0)+')"><div><div class="detail-kicker">Fabric · 1.21.4</div><h2>Northstar</h2><p>Last played 12 minutes ago</p></div></div>'+panel('Instance health',conflict)+panel('Details',rows([['Minecraft','1.21.4'],['Loader','Fabric'],['Instance type','Modded'],['Last played','12 minutes ago']])+actions(action('Installed mods','mods'),action('Settings','instanceprefs')))+panel('Activity',rows([['Time played','84h 12m'],['Sessions','38'],['Worlds','3'],['Screenshots','24']])+actions(action('Worlds','worlds'),action('Screenshots','shots')));
  } else if(id==='mods'){
    const indices=[0,1,2,3,4,5,6,7,9];
    const inspector=(n)=>'<div class="detail-inspect">'+badge(n,72)+'<h2>'+mods[n][0]+'</h2>'+rows([['Version',mods[n][1]],['Loader','Fabric'],['Minecraft','1.21.4'],['Status','Enabled']])+([0,7].includes(n)?'<div class="detail-warning">Conflict with '+(n===0?'Indium':'Sodium')+'</div>':'')+actions(action('Information','modinfo'),action('Change version','versions'),action('Open folder'),action('Disable'),action('Remove'))+'</div>';
    if(v==='B'){
      body='<div class="detail-console">'+indices.map((n,i)=>'<input class="detail-radio" type="radio" name="detail-selected" id="detail-select-'+n+'" '+(i===0?'checked':'')+'>').join('')+'<section class="detail-panel"><h2>Installed mods</h2><div class="detail-tools"><div class="detail-field">'+ico('search',19)+' &nbsp; Search installed mods</div>'+seg(['All','Enabled','Disabled','Conflicts'])+'</div>'+indices.map(n=>'<label class="detail-item" for="detail-select-'+n+'">'+modrow(mods[n],n)+'</label>').join('')+'</section><section class="detail-panel"><h2>Inspector</h2>'+indices.map(n=>'<div class="detail-inspector detail-for-'+n+'">'+inspector(n)+'</div>').join('')+'</section></div>';
    }else{
      body=conflict+panel('Installed mods', '<div class="detail-tools"><div class="detail-field">'+ico('search',19)+' &nbsp; Search installed mods</div>'+seg(['All','Enabled','Disabled','Conflicts'])+'</div><div class="detail-list">'+list(indices)+'</div>');
    }
  } else if(id==='modinfo'){
    body=panel('Sodium', '<div class="detail-feature">'+badge(0,96)+'<div><h3>Sodium</h3><p>0.6.13 · Fabric</p></div></div>'+rows([['Game version','1.21.4'],['Build','Fabric'],['File','sodium-fabric-0.6.13+mc1.21.4.jar'],['Enable mod','On']])+ '<div class="detail-warning">Conflicts with Indium. Disable Indium to resolve the conflict.</div>'+actions(action('Change version','versions'),action('Open folder'),action('Back to list','mods'),action('Remove mod')));
  } else if(id==='versions'){
    body=panel('Available builds',rows([['Current','Sodium 0.6.13'],['Minecraft','1.21.4'],['Loader','Fabric']])+['0.6.13','0.6.12','0.6.11'].map((x,i)=>'<div class="detail-pair"><strong>'+x+'</strong><span>Fabric · 1.21.4</span>'+action(i?'Install':'Installed')+'</div>').join('')+actions(action('Back to mod','modinfo'),action('Back to list','mods')));
  } else if(id==='packs'||id==='shaders'){
    const sh=id==='shaders',collection=sh?[['Complementary','5.4 · Iris','Reimagined',8,2],['BSL Shaders','8.4 · Iris','Balanced',1,0],['MakeUp','9.1 · Iris','Ultra Fast',9,3]]:[['Faithful 32×','1.21.4 · 32×','Textures',5,0],['Fresh Animations','1.9.4 · 16×','Entities',6,2],['Stay True','1.21 · 16×','Environment',4,3]];
    const toolbar=section(sh?'Installed shaders':'Installed packs',row(search(sh?'Search shaders…':'Search packs…',290),btn('Open folder','folder-open'),btn('Add content','plus','primary','discover')));
    const cards=collection.map(([name,meta,tagline,icon,art],i)=>`<div class="packEntry"><div class="packArt" style="background-image:linear-gradient(0deg,#070e1c77,transparent),url(${img(art)})"></div><div class="packCopy">${row(badge(icon,53),pair(name,meta))}<span class="muted">${tagline}</span><div class="row">${i?btn('Enable','plus','small'):tag('Enabled','check')}${iconBtn('ellipsis','','More')}</div></div></div>`).join('');
    body='<div class="packLayout">'+toolbar+'<div class="packList">'+cards+'</div></div>';

  } else if(id==='worlds'){
    body=panel('Local worlds','<div class="detail-gallery">'+['Northstar Survival','Creative Testing','Hardcore'].map((x,i)=>'<article><div class="detail-scene" style="background-image:url('+img([0,2,3][i])+')"></div><h3>'+x+'</h3><p>'+(i?'Last played 3 days ago':'Last played 12 minutes ago')+'</p>'+actions(action('Transfer','transfer'),action('Back up','backups'))+'</article>').join('')+'</div>');
  } else if(id==='savedservers'||id==='backups'){
    const archive=id==='backups',entries=archive?[['Northstar Survival','Today · 18:24','248 MB','Automatic',0],['Creative Testing','Yesterday · 16:40','84 MB','Manual',2],['Northstar Survival','Dec 17 · 21:15','231 MB','Manual',0]]:[['Pine Valley','play.pine.example','14 / 40','24 ms',0],['Highland SMP','highland.example','7 / 24','36 ms',2],['Reef Network','reef.example','128 / 500','48 ms',3]];
    const toolbar=section(archive?'World backups':'Multiplayer',row(search(archive?'Search backups…':'Search servers…',270),archive?seg(['All','Auto','Manual']):btn('Refresh','refresh-cw'),btn(archive?'Create backup':'Add server','plus','primary',archive?'':'addserver')));
    const cards=entries.map(([name,meta,info,status,art],i)=>`<div class="fileEntry">${cover(art,74)}${pair(name,meta)}<span>${info}</span>${tag(status,archive?'archive':'wifi')}<div class="row">${btn(archive?'Restore':'Join',archive?'rotate-cw':'play-filled','small')}${iconBtn('ellipsis','','More')}</div></div>`).join('');
    body='<div class="fileLayout">'+toolbar+'<div class="fileList">'+cards+'</div></div>';

  } else if(id==='shots'){
    body=panel('Screenshots','<div class="detail-gallery">'+[0,2,3,1].map((n,i)=>'<article><div class="detail-scene" style="background-image:url('+img(n)+')"></div><h3>Screenshot '+(i+1)+'</h3><p>Northstar · 1920 × 1080</p></article>').join('')+'</div>'+actions(action('Open folder')));
  } else if(id==='diagnostics'){
    body=panel('Instance health','<p>Last check · Just now</p>'+actions(action('Reset config'),action('Launch safe mode'),action('Logs','logs')))+panel('Warnings · 1',conflict+rows([['Affected mods','Sodium · Indium'],['Severity','Conflict']])+actions(action('Open content','mods'),action('Ignore warning')));
  } else if(id==='instanceprefs'){
    body=panel('General',fields([['Instance name','Northstar'],['Appearance preset','Automatic'],['Instance picture','Choose picture']]))+panel('Runtime',fields([['Memory limit','4096 MB'],['Java path','Automatic'],['JVM arguments','Version defaults'],['Window size','Default']])+actions(action('Move to trash','confirm'),action('Cancel','overview'),action('Save changes')));
  }
  const header='<header class="detail-header"><div><div class="detail-kicker">Northstar / Instance</div><h1>'+titles[id]+'</h1><p>Fabric · Minecraft 1.21.4</p></div>'+actions(btn('Instances','arrow-left','quiet','instances'),btn('Logs','terminal','','logs'),btn('Play','play-filled','primary'))+'</header>';
  return '<div class="detail detail-'+id+' detail-v'+v+'"><div class="detail-inner">'+header+'<nav class="detail-nav">'+nav+'</nav><main class="detail-body">'+body+'</main></div></div>';
}
