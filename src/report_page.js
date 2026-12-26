(function(){
// 문제 알리기 · 업데이트 판. 안쪽(WASM)이 멈춰도 열리도록 화면 쪽에서만 그림. 가리기는 모두 실행 파일(report.rs)이 함
if(location.hash.indexOf('#print')==0)return;
var acts=[],errs=[];
function now(){var d=new Date();return d.toTimeString().slice(0,8)}
// 동작은 「이름」만. 글자 입력 · 입력칸의 값 · 단추에 보이는 글은 적지 않음
function note(kind,id){id=String(id||'');if(!/^[A-Za-z0-9_.:+\-#\[\]]{1,40}$/.test(id))return;acts.push(now()+' '+kind+' '+id);if(acts.length>100)acts.shift()}
window.__pasNote=function(id){note('동작',id)};
addEventListener('click',function(e){var b=e.target&&e.target.closest&&e.target.closest('button,[data-do],[data-act]');if(b)note('누름',b.getAttribute('data-do')||b.getAttribute('data-act')||b.id)},true);
addEventListener('keydown',function(e){var f=/^(F\d+|Delete|Escape)$/.test(e.code);if(!(f||e.ctrlKey||e.metaKey||e.altKey)||/^(Control|Alt|Shift|Meta)/.test(e.code))return;note('글쇠',(e.ctrlKey||e.metaKey?'Ctrl+':'')+(e.altKey?'Alt+':'')+(e.shiftKey?'Shift+':'')+e.code.replace(/^(Key|Digit)/,''))},true);
function err(s){errs.push(now()+' '+String(s).slice(0,600));if(errs.length>50)errs.shift()}
addEventListener('error',function(e){err((e.message||'error')+(e.lineno?' @'+e.lineno+':'+e.colno:''))});
addEventListener('unhandledrejection',function(e){err('rejection '+(e.reason&&e.reason.message||e.reason))});
var ce=console.error;console.error=function(){try{err([].slice.call(arguments).map(String).join(' '))}catch(x){}return ce.apply(console,arguments)};

function el(t,css,text){var x=document.createElement(t);if(css)x.style.cssText=css;if(text!=null)x.textContent=text;return x}
function post(path,body){return fetch(path,{method:'POST',headers:{'x-pas-token':window.__pasToken||''},body:JSON.stringify(body)}).then(function(r){if(!r.ok)return r.text().then(function(t){throw t||r.status});return r.json()})}
var BTN='font:inherit;padding:6px 14px;border-radius:7px;cursor:pointer;border:1px solid var(--line2,#9aa7aa);background:var(--sf,#fff);color:var(--t1,#1B272B)';
var FLD=';background:var(--sf,#fff);color:var(--t1,#1B272B);border:1px solid var(--line2,#9aa7aa);border-radius:6px;padding:6px 8px';
var PRI='font:inherit;padding:6px 14px;border-radius:7px;cursor:pointer;border:0;background:#E0A23A;color:#1B272B;font-weight:700';
function info(){var d=document,m=navigator.userAgent.match(/(Edg|Whale|Firefox|Chrome|Safari)\/(\d+)/);var z=d.querySelector('#z');
return {win:innerWidth+'x'+innerHeight,ratio:Math.round(devicePixelRatio*100)/100,browser:m?(m[1]=='Edg'?'Edge':m[1])+' '+m[2]:'',zoom:z?Math.round(z.value*100)+'%':'',pages:d.querySelectorAll('#pages .sheet[data-p]').length,blocks:d.querySelectorAll('#pages .blk[data-k]').length}}
// 아직 저장하지 않은 인적사항도 가릴 수 있게 (실행 파일이 가리는 데만 쓰고 적지 않음)
function typed(){var o={},n=0;[].forEach.call(document.querySelectorAll('textarea.pIn, .pv[data-pk]:not(.pv0)'),function(i){var v=(i.value!=null?i.value:i.textContent||'').trim(),k=i.getAttribute('data-k')||i.getAttribute('data-pk')||('값'+(++n));if(v.length>=2&&v.length<300)o[k]=v});return {'인적사항':o}}
function crashes(){try{return JSON.parse(localStorage.getItem('pas-crash-log')||'[]')}catch(e){return []}}
var CSS='body.pas-mask #board,body.pas-mask #side,body.pas-mask .intro,body.pas-mask #tabs,body.pas-mask .tmeta,body.pas-mask #mbar .mdoc,body.pas-mask #cl,body.pas-mask #ftb,body.pas-mask .toast,body.pas-mask #updBar,body.pas-mask #openNote,body.pas-mask .bld:not(#repDlg){filter:blur(14px)!important}body.pas-mask #pasCrash textarea{color:transparent}';

var box=null,styled=false;
function close(){if(box){box.remove();box=null}}
function open(){
if(box)return;
if(!styled){styled=true;try{var sheet=new CSSStyleSheet();sheet.replaceSync(CSS);document.adoptedStyleSheets=[].concat([].slice.call(document.adoptedStyleSheets),[sheet])}catch(e){}}
box=el('div','position:fixed;inset:0;z-index:2147483647;background:rgba(20,28,31,.55);display:flex;align-items:center;justify-content:center;font:13px/1.6 sans-serif');box.id='repDlg';box.className='bld on';
var w=el('div','background:var(--sf,#fff);color:var(--t1,#1B272B);border-radius:12px;padding:18px 22px;width:min(720px,calc(94vw/var(--uiz,1)));max-height:calc(92vh/var(--uiz,1));overflow:auto;box-shadow:0 12px 40px rgba(0,0,0,.4)');w.setAttribute('role','dialog');w.setAttribute('aria-label','문제 알리기');
var head=el('div','display:flex;align-items:center;gap:8px');head.append(el('b','font-size:16px;flex:1','문제 알리기'));var x=el('button',BTN,'닫기');x.type='button';x.id='repClose';x.onclick=close;head.append(x);
var say=el('textarea','width:100%;height:70px;font:inherit;box-sizing:border-box'+FLD);say.id='repNote';say.placeholder='예: 칸을 옮긴 뒤 저장이 안 돼요';
var pre=el('textarea','width:100%;height:220px;font:12px/1.5 ui-monospace,Consolas,monospace;box-sizing:border-box;white-space:pre-wrap'+FLD);pre.id='repText';pre.value='담길 내용을 만드는 중…';
var edited=false,seq=0,timer=0,png=null;
var redo=el('button',BTN+';display:none','처음부터 다시 만들기');redo.type='button';
function body(){return {info:info(),note:say.value,actions:acts,errors:crashes().concat(errs),doc:typed()}}
function make(){var n=++seq;return post('/api/report/preview',body()).then(function(j){if(n==seq&&!edited){pre.value=j.text;go.disabled=false}}).catch(function(e){if(n==seq){pre.value='';msg.textContent='담길 내용을 만들지 못했습니다. 검은 창이 켜져 있는지 보고 다시 열어 주세요. '+e}})}
say.oninput=function(){clearTimeout(timer);if(edited)return;go.disabled=true;timer=setTimeout(make,300)};
pre.oninput=function(){edited=true;say.disabled=true;redo.style.display='';go.disabled=false};
redo.onclick=function(){edited=false;say.disabled=false;redo.style.display='none';make()};
var pic=el('div','margin-top:10px');
var shot=el('button',BTN,'화면 그림 넣기');shot.type='button';shot.id='repShot';
var drop=el('button',BTN+';display:none','그림 빼기');drop.type='button';
var blurL=el('label','margin-left:10px');var blur=el('input');blur.type='checkbox';blur.checked=true;blur.id='repBlur';blurL.append(blur,document.createTextNode(' 글과 그림 흐리게'));
var img=el('img','display:none;max-width:100%;border:1px solid #ccd;margin-top:8px');img.alt='담길 화면 그림';
drop.onclick=function(){png=null;img.style.display='none';img.removeAttribute('src');drop.style.display='none'};
shot.onclick=function(){capture(blur.checked).then(function(u){png=u.slice(u.indexOf(',')+1);img.src=u;img.style.display='block';drop.style.display='';msg.textContent='아래 그림을 확인해 주세요. 보이면 안 되는 것이 있으면 「그림 빼기」를 누르세요.'}).catch(function(e){msg.textContent=typeof e=='string'?e:'화면 그림을 넣지 않았습니다.'})};
pic.append(shot,' ',drop,blurL,img);
var go=el('button',PRI,'폴더에 저장');go.type='button';go.id='repSave';go.disabled=true;
var openB=el('button',BTN+';display:none','폴더 열기');openB.type='button';openB.id='repOpen';
var row=el('div','margin-top:12px;display:flex;gap:8px;align-items:center;flex-wrap:wrap');row.append(go,openB,redo);
var msg=el('div','margin-top:8px;white-space:pre-wrap');msg.id='repMsg';msg.setAttribute('role','status');
go.onclick=function(){go.disabled=true;var b=body();b.text=pre.value;if(png)b.png=png;post('/api/report/save',b).then(function(j){msg.textContent='저장했습니다: 10_배치표 내보내기 안의 '+j.dir+'\n인터넷으로는 보내지 않았습니다. 필요하면 이 폴더를 직접 전해 주세요.';openB.style.display='';openB.onclick=function(){post('/api/report/open',{dir:j.dir}).catch(function(e){msg.textContent='폴더를 열지 못했습니다: '+e})}}).catch(function(e){go.disabled=false;msg.textContent='저장하지 못했습니다: '+e})};
w.append(head,el('div','margin:6px 0 10px','아래 내용만 담습니다. 문서의 글과 그림, 파일 이름, 폴더 자리, 열쇠는 뺍니다. 인터넷으로는 아무것도 보내지 않습니다.'),el('div','font-weight:700','무슨 일이 있었나요'),say,el('div','font-weight:700;margin-top:10px','담길 내용 (지우거나 고칠 수 있습니다)'),pre,pic,row,msg);
box.append(w);
box.addEventListener('keydown',function(e){e.stopPropagation();if(e.key=='Escape'){e.preventDefault();close()}});
(document.getElementById('pasCrash')||document.body).appendChild(box);say.focus();make()}
// 화면 그림: 브라우저가 한 번 묻고, 이 창 그림만 받음
function capture(mask){
if(!navigator.mediaDevices||!navigator.mediaDevices.getDisplayMedia)return Promise.reject('이 브라우저에서는 화면 그림을 넣을 수 없습니다.');
return navigator.mediaDevices.getDisplayMedia({video:{displaySurface:'browser'},audio:false,preferCurrentTab:true,selfBrowserSurface:'include'}).then(function(s){
var tr=s.getVideoTracks()[0],kind=tr.getSettings().displaySurface;
function stop(){s.getTracks().forEach(function(t){t.stop()});document.body.classList.remove('pas-mask');if(box)box.style.visibility=''}
if(kind&&kind!='browser'){stop();return Promise.reject('이 창만 담을 수 있습니다. 고르는 창에서 지금 이 탭을 골라 주세요.')}
box.style.visibility='hidden';if(mask)document.body.classList.add('pas-mask');
var v=document.createElement('video');v.muted=true;v.srcObject=s;
return v.play().then(function(){return new Promise(function(k){setTimeout(k,600)})}).then(function(){var k=Math.min(1,1600/(v.videoWidth||1600)),c=document.createElement('canvas');c.width=Math.round(v.videoWidth*k);c.height=Math.round(v.videoHeight*k);c.getContext('2d').drawImage(v,0,0,c.width,c.height);var u=c.toDataURL('image/png');stop();return u},function(e){stop();throw e})})}
window.__pasReport=open;

// ── 업데이트 (설정 창 안의 판). 실제로 바꾸는 일은 업데이터(upd.rs)의 것을 그대로 부름
window.__pasUpdMode=function(){try{return localStorage.getItem('pas-upd')=='off'?'off':'auto'}catch(e){return 'auto'}};
window.__pasUpdPanel=function(host,check,live){
if(!host)return;host.textContent='';
function c(t,k,x){var e=el(t,null,x);if(k)e.className=k;return e}
function bt(id,x,k){var b=c('button','sm'+(k||''),x);b.type='button';if(id)b.id=id;return b}
function row(n,line,under){var r=c('div','sr'),v=c('div','ct'),l=c('div','line');l.append.apply(l,line);v.append(l);(under||[]).forEach(function(u){v.append(u)});r.append(c('div','nm',n),v);host.append(r)}
if(!live)host.append(c('p','off','새 버전을 확인하고 바꾸는 일은 PAS 프로그램으로 열었을 때 할 수 있습니다.'));
var ver=c('span'),h=document.querySelector('header.top .ver');ver.id='setVer';ver.textContent=h?h.textContent.trim():'';
var news=bt('','바뀐 내용 보기');news.setAttribute('data-set','news');row('지금 버전',[ver,news]);
var tl=c('label','tgl'),t=el('input'),ts=c('span');t.type='checkbox';t.id='setAutoUpd';t.setAttribute('role','switch');t.setAttribute('aria-label','자동 업데이트');t.checked=window.__pasUpdMode()!='off';t.disabled=!live;
function word(){ts.textContent=t.checked?'켜짐':'꺼짐'}word();
t.onchange=function(){try{localStorage.setItem('pas-upd',t.checked?'auto':'off')}catch(e){}word()};
tl.append(t,ts);row('자동 업데이트',[tl],[c('p','nt','켜 두면 새 버전이 들어왔을 때 알립니다. 알림을 누르면 저장한 뒤 새 버전으로 바꿉니다. 묻지 않고 바꾸지는 않습니다.')]);
var out=c('span',null,live?'아직 확인하지 않았습니다':'');out.id='setUpdOut';out.setAttribute('role','status');var go=c('span'),bad=c('p','er'),b=bt('setCheck','지금 확인');bad.setAttribute('role','alert');bad.hidden=true;b.disabled=!live;row('새 버전',[out,go,b],[bad]);
var old=c('details');old.id='setOld';old.append(c('summary',null,'돌아가는 차례 보기'));
var ol=el('ol');['지금 작업을 저장하고 PAS 화면을 모두 닫습니다. 검은 창도 저절로 꺼집니다.','05_프로그램 제작(GUI_EXE) 폴더의 _Old 안에서 돌아갈 버전의 파일을 복사합니다.','05 폴더에 붙여 넣고, 지금의 PAS_포트폴리오.exe 는 다른 이름으로 바꾼 뒤 붙여 넣은 파일의 이름을 PAS_포트폴리오.exe 로 바꿉니다.','다시 켜고, 여기서 「자동 업데이트」를 끕니다. 새 버전 알림에서 「저장하고 새 버전으로」를 누르면 다시 새 버전이 됩니다.'].forEach(function(x){ol.append(c('li',null,x))});
old.append(ol,c('p','nt','새 버전에서 더한 것은 옛 버전에서 안 보일 수 있습니다.'));
var list=c('span',null,live?'옛 버전을 살펴보는 중입니다':'프로그램 폴더의 _Old 에 모아 둡니다');row('옛 버전',[list],[old]);
if(!live)return;
function ask(){return fetch('/api/update',{headers:{'x-pas-token':window.__pasToken||''},cache:'no-store'}).then(function(r){if(!r.ok)throw r.status;return r.json()})}
function show(j,say){ver.textContent=j.ver;list.textContent=j.old.length?j.old.join(', '):'모아 둔 옛 버전이 아직 없습니다';
if(!say)return;go.textContent='';if(!j.found){out.textContent='최신 버전입니다. 오늘 '+now().slice(0,5)+'에 확인했습니다';return}
out.textContent='새 버전 '+j.found+'이(가) 있습니다';if(window.__pasUpdGo){var g=bt('setUpdGo','저장하고 새 버전으로',' pri');g.onclick=function(){g.disabled=true;window.__pasUpdGo()};go.append(g)}}
b.onclick=function(){b.disabled=true;bad.hidden=true;go.textContent='';out.textContent='확인하는 중입니다';ask().then(function(j){show(j,true)}).catch(function(){out.textContent='';bad.hidden=false;bad.textContent='확인하지 못했습니다. 검은 창이 켜져 있는지 봐 주세요.'}).then(function(){b.disabled=false})};
if(check)b.onclick();else ask().then(function(j){show(j,false)}).catch(function(){list.textContent='옛 버전을 살펴보지 못했습니다'})};
})();
