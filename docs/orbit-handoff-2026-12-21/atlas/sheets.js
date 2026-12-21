function sheetPage(id,v) {
  const close = '<button class="sheet-x" data-go="back" aria-label="Close">×</button>';
  const action = (s,kind='',go='') => '<button class="sheet-btn '+kind+'"'+(go?' data-go="'+go+'"':'')+'>'+s+'</button>';
  const back = action('Cancel','','back');
  const field = (label,value,hint='') => '<div class="sheet-field"><label>'+label+'</label><div class="sheet-input">'+value+'</div>'+(hint?'<small>'+hint+'</small>':'')+'</div>';
  const chips = (items,selected=0) => '<div class="sheet-chips">'+items.map((s,i)=>'<span class="'+(i===selected?'sheet-selected':'')+'">'+s+'</span>').join('')+'</div>';
  const row = (symbol,title,sub,tail='') => '<div class="sheet-row"><span class="sheet-icon">'+symbol+'</span><div class="sheet-grow"><strong>'+title+'</strong><small>'+sub+'</small></div>'+tail+'</div>';
  const meter = n => '<div class="sheet-meter"><i style="width:'+n+'%"></i></div>';
  const section = s => '<h3 class="sheet-label">'+s+'</h3>';
  const foot = (...a) => '<div class="sheet-foot">'+a.join('')+'</div>';
  const head = (k,t,d='') => '<header class="sheet-head"><div class="sheet-kicker">'+k+'</div><h2>'+t+'</h2>'+(d?'<p>'+d+'</p>':'')+'</header>';
  const sample = (n,l,s) => row(n,l,s,action('Open','','overview'));
  const logs = '<div class="sheet-terminal">'+[
    ['08:41:12','INFO','Loading Minecraft 1.21.4 with Fabric Loader 0.16.10'],
    ['08:41:12','INFO','Loading 58 mods'],
    ['08:41:13','INFO','Fabric API 0.119.2+1.21.4 initialized'],
    ['08:41:15','INFO','Backend library: LWJGL 3.3.3'],
    ['08:41:17','WARN','Resource pack metadata uses an older format'],
    ['08:41:19','INFO','Reloading resource manager'],
    ['08:41:22','INFO','Connecting to Northstar world'],
    ['08:41:24','INFO','Loaded 0 advancements']
  ].map(l=>'<div><time>'+l[0]+'</time><b class="sheet-'+l[1].toLowerCase()+'">'+l[1]+'</b><span>'+l[2]+'</span></div>').join('')+'</div>';
  let content = '', wide = false, menu = false;
  switch(id) {
    case 'jump':
      content = head('Navigation','Quick Jump','Search pages, instances and actions.')+
        '<div class="sheet-input sheet-search">'+ico('search',18)+' &nbsp; Search VortexMC… <kbd>ESC</kbd></div>'+
        section('Pages')+row(ico('house',22),'Home','Launcher overview','<kbd>↵</kbd>')+
        row(ico('boxes',22),'Instances','Manage your installations')+row(ico('compass',22),'Discover','Browse mods and modpacks')+
        section('Instances')+row(cover(0,44),'Northstar','Fabric · 1.21.4')+row(cover(2,44),'Meadowcraft','Vanilla · 1.21.5'); break;
    case 'downloads':
      wide = true;
      content = head('Activity','Downloads','Transfer queue and installation progress.')+
        '<div class="sheet-stats"><div><small>Active</small><strong>2</strong></div><div><small>Speed</small><strong>8.4 MB/s</strong></div><div><small>Remaining</small><strong>42 MB</strong></div></div>'+
        section('In progress')+row(ico('download',22),'Fabric API','Northstar · 12.8 / 18.4 MB','<b class="sheet-accent">70%</b>')+meter(70)+
        row(ico('download',22),'Minecraft assets','Northstar · 24.6 / 61.2 MB','<b class="sheet-accent">40%</b>')+meter(40)+
        section('Completed')+row(ico('check',22),'Sodium','Northstar · Installed')+row(ico('check',22),'Fabric Loader','Northstar · Installed')+
        foot(action('Pause all'),action('Resume all'),action('Clear completed')); break;
    case 'notifications':
      content = head('Activity','Notifications','Recent launcher activity.')+
        section('Today')+row(ico('check',22),'Installation complete','Sodium was installed in Northstar · 12 min ago')+
        row(ico('download',22),'Download started','Fabric API · Northstar · 16 min ago')+
        row(ico('compass',22),'Update available','A newer version of Iris is available · 1 h ago')+
        foot(action('Mark all as read'),action('Clear notifications')); break;
    case 'accountmenu':
      menu=true;
      content=head('Account','Pablo','Microsoft account')+
         row(avatar(0,44),'Pablo','Microsoft','<b class="sheet-accent">Active</b>')+
         row(avatar(1,44),'River','Offline')+row(avatar(3,44),'Ember','Ely.by')+
         action('Manage accounts','sheet-primary','accounts')+action('Add account','','addaccount');break;
    case 'refresh':
      menu=true;
      content=head('VortexMC','Updates','Last checked 12 minutes ago')+
        row(ico('circle-check',24),'Up to date','Version 1.3.3')+action('Check for updates','sheet-primary','updates');break;
    case 'picker':
      content = head('Library','Select instance','Choose an instance to work with.')+
        row(cover(0,44),'Northstar','Fabric · 1.21.4','<b class="sheet-accent">Selected</b>')+
        row(cover(2,44),'Meadowcraft','Vanilla · 1.21.5')+row(cover(3,44),'Wild Isles','NeoForge · 1.21.1')+
        row(cover(1,44),'Polar Night','Horizon · 1.21.4')+foot(back,action('New instance','','newinstance'),action('Select instance','sheet-primary','home')); break;
    case 'logs':
      wide = true;
      content = head('Diagnostics','Game log','Northstar · Running')+
        chips(['Game','Launcher'])+'<div class="sheet-tools"><div class="sheet-input">'+ico('search',18)+' &nbsp; Filter lines</div>'+action('Refresh')+action('Export')+action('Open folder')+'</div>'+
        '<div class="sheet-logbody"><aside class="sheet-logmeta">'+section('Session')+row(cover(0,44),'Northstar','Fabric · 1.21.4')+section('Output')+row('●','Live console','Following newest lines')+'</aside>'+logs+'</div><div class="sheet-foot"><span class="sheet-accent">● Following live output</span><small>8 lines</small></div>'; break;
    case 'newinstance': {
      wide = true;
      const name = field('Name','New instance');
      const loader = chips(['Vanilla','Fabric','Forge','NeoForge','Horizon'],1);
      const versions = section('Minecraft version')+'<div class="sheet-list">'+['1.21.5','1.21.4','1.21.3','1.21.1'].map((s,i)=>'<div class="sheet-option '+(i===1?'sheet-selected':'')+'">'+s+(i===1?' <b>✓</b>':'')+'</div>').join('')+'</div><small>□ &nbsp; Show snapshots</small>';
      content = head('Library','New instance','Configure a Minecraft installation.')+chips(['New','Copy existing'])+
        (v!=='C'?'<div class="sheet-formsplit"><div>'+name+section('Loader')+loader+'</div><div>'+versions+'</div></div>':name+section('Loader')+loader+versions)+
        foot(back,action('Create instance','sheet-primary','instances')); break;
    }
    case 'import':
      content=head('Library','Import instance','Choose a folder, a ZIP archive or a modpack file.')+
        chips(['Folder','ZIP archive','Modpack'],2)+'<div class="sheet-drop">'+ico('file-archive',36)+'<strong>Choose a modpack</strong><small>Modrinth or CurseForge</small>'+action('Browse files')+'</div>'+
        section('Found on this computer')+row(cover(2,44),'Meadowcraft','Vanilla · 1.21.5',action('Review'))+foot(back,action('Import','sheet-primary','instances'));break;
    case 'transfer':
      content=head('Worlds','Transfer world','Northstar Survival · Minecraft 1.21.4')+
        chips(['Copy','Move'])+section('Destination')+row(cover(2,44),'Meadowcraft','Vanilla · 1.21.5','<b class="sheet-accent">Selected</b>')+row(cover(1,44),'Polar Night','Horizon · 1.21.4')+
        section('If a world has the same name')+chips(['Keep both (rename)','Replace it','Skip it'])+
        '<div class="row">'+ico('circle-check',19)+'Back up first</div>'+foot(back,action('Copy world','sheet-primary','worlds'));break;
    case 'review':
      content = head('Discover','Review installation','Install into Northstar · Fabric 1.21.4')+
        row(badge(0,44),'Sodium','Version 0.6.13 · Client mod')+section('Dependencies')+
        row(ico('check',22),'Fabric API','Required · Already installed')+
        field('Target instance','Northstar &nbsp; ▾')+foot(back,action('Install','sheet-primary','mods')); break;
    case 'blocked':
      content=head('Northstar','This instance may not start','Two installed mods conflict with each other.')+
        row(badge(7,44),'Indium and Sodium','Sodium includes the rendering features Indium provides.')+
        action('Disable Indium','sheet-primary','mods')+action('Open diagnostics','','diagnostics')+
        foot(back,action('Launch anyway','sheet-danger'));break;
    case 'addserver':
      content = head('Servers','Add server','Save a multiplayer server to your list.')+
        field('Server name','My server')+field('Server address','play.example.net','Include a port if the server uses a custom port.')+
        field('Instance','Northstar · Fabric 1.21.4 &nbsp; ▾')+foot(back,action('Save server','sheet-primary','savedservers')); break;
    case 'createserver':
      wide = true;
      content = head('Servers','Create server','Configure a local Minecraft server.')+
        '<div class="sheet-formsplit"><div>'+field('Server name','Northstar Server')+section('Server software')+chips(['Vanilla','Fabric','Paper'],2)+
        field('Minecraft version','1.21.4 &nbsp; ▾')+'</div><div>'+section('Settings')+field('Port','25565')+
        field('Memory (MB)','4096')+'<div class="row">'+ico('square',18)+'Offline mode</div><div class="row">'+ico('square',18)+'I agree to the Minecraft EULA</div>'+'</div></div>'+
        foot(back,action('Create server','sheet-primary','servers')); break;
    case 'confirm':
      content = head('Confirmation','Move to trash?','Northstar will be moved to Trash.')+
        row(cover(0,44),'Northstar','Fabric · 1.21.4 · 84h 12m')+
        foot(back,action('Move to trash','sheet-danger','trash')); break;
    case 'close':
      content = head('VortexMC','Close launcher?','A game session is still running.')+
        row(cover(0,44),'Northstar','Running · Fabric 1.21.4')+
        foot(back,action('Keep running','','back'),action('Stop game and close','sheet-danger','back')); break;
    case 'addaccount':
      content = head('Identity','Add account','Choose how to sign in.')+
        row(ico('layout-grid',22),'Microsoft account','Sign in to play with a licensed account',action('Sign in','sheet-primary'))+
        row(ico('globe',21),'Ely.by','Sign in with Ely.by',action('Sign in','','ely'))+row(ico('user-round',22),'Offline account','Create a local player profile',action('Add','','offline'))+
        foot(back); break;
    case 'offline':
      content = head('Identity','Offline account','Create a local player identity.')+
        field('Username','Player','Use 3–16 letters, numbers or underscores.')+
        foot(back,action('Add account','sheet-primary','accounts')); break;
    case 'ely':
      content = head('Identity','Ely.by','Configure the external skin and authentication service.')+
        field('Username','Player')+field('Password','••••••••')+
        foot(back,action('Sign in','sheet-primary','accounts')); break;
    default: content = head('VortexMC','Details')+foot(back);
  }
  const layout = v==='A'?(menu?'anchor':wide?'wide':'float'):v==='B'?(id==='logs'?'work':'pane'):'orbit';
  return '<div class="sheet sheet-id-'+id+' sheet-'+v+' sheet-'+layout+(wide?' sheet-large':'')+'"><div class="sheet-card">'+close+'<div class="sheet-content">'+content+'</div></div></div>';
}
