(() => {
  const KEY='STUB'; const yomu=()=>JSON.parse(localStorage.getItem(KEY)||'{}'); const kaku=(o)=>localStorage.setItem(KEY,JSON.stringify(o));
  window.yobi=[]; window.dashita=[];
  const snap=(p,d)=>({id:p.split('/').at(-1),exists:!!d,data:()=>d,metadata:{fromCache:false,hasPendingWrites:false}});
  const aida=()=>new Promise(r=>setTimeout(r,window.OSOI||5));
  const doc=(p)=>({id:p.split('/').at(-1),path:p,
    async get(){await aida();window.yobi.push('get '+p);if(window.KIRE)throw{code:'unavailable'};return snap(p,yomu()[p]);},
    async set(d){await aida();window.yobi.push('set '+p);if(window.KIRE)throw{code:'unavailable'};const n=new Blob([JSON.stringify(d)]).size;if(n>262144)throw{code:'invalid_argument',message:'over '+n};const o=yomu();o[p]=JSON.parse(JSON.stringify(d));kaku(o);},
    async update(d){await aida();const o=yomu();if(!o[p])throw{code:'invalid_argument'};Object.assign(o[p],d);kaku(o);},
    async delete(){await aida();const o=yomu();delete o[p];kaku(o);},
    async acquire(){await aida();if(window.KIRE)throw{code:'unavailable'};return{acquired:true};}});
  const q=(c,ord,lim)=>({orderBy:(f,d)=>q(c,[f,d],lim),limit:(n)=>q(c,ord,n),doc:(i)=>doc(c+'/'+i),async get(){await aida();if(window.KIRE)throw{code:'unavailable'};
    let r=Object.entries(yomu()).filter(([p])=>p.startsWith(c+'/')).map(([p,d])=>snap(p,d)); if(ord)r.sort((a,b)=>(a.data()[ord[0]]<b.data()[ord[0]]?1:-1)*(ord[1]==='desc'?1:-1)); return{docs:r.slice(0,lim),metadata:{fromCache:false}};}});
  // Claude の代はり。KOTAE に置いた物を順に返す（{text}・{code}）。約束に合はぬ問ひは本物と同じく斷る
  window.KOTAE=[]; window.todoita=[];
  const sample=async(t,o={})=>{await aida();
    if(!Array.isArray(t)||t[0].role!=='user'||t.at(-1).role!=='user'||t.some(x=>!x.content||!['user','assistant'].includes(x.role)))throw{code:'invalid_request',message:'turns'};
    window.todoita.push(t); const k=window.KOTAE.shift()||{text:'空'}; const s=k.text||''; let d='';
    for(let i=0;i<s.length;i+=9){if(o.signal&&o.signal.aborted)throw{code:'cancelled',text:d||undefined};d+=s.slice(i,i+9);o.onText&&o.onText({text:d,delta:s.slice(i,i+9)});await new Promise(r=>setTimeout(r,k.osoi||5));}
    if(k.code)throw{code:k.code,text:k.code==='refused'?undefined:d||undefined}; return{text:s,truncated:!!k.kire,modelTierApplied:'default'};};
  // 口述の代役。失敗は本物と同じく、樣子と答への兩方で知らせる。止めた後に最後の文が屆く
  const te={},kikitori={onPartial:(f)=>{te.p=f},onFinal:(f)=>{te.f=f},onState:(f)=>{te.s=f},te,noko:'',
    start:async(o)=>{kikitori.go=o;if(window.DAME){te.s({state:'idle',reason:window.DAME});throw {code:window.DAME};}te.s({state:'starting'});te.s({state:'listening'});},
    stop:async()=>{te.s({state:'finishing'});await new Promise(r=>setTimeout(r,60));if(kikitori.noko)te.f({text:kikitori.noko});kikitori.noko='';te.s({state:'idle',reason:'stopped'});}};
  window.kikitori=kikitori;
  window.claude={use:async(n)=>n==='db'?{collection:(c)=>q(c),doc}:n==='sample'?(window.NASHI?null:sample):n==='dictation'?kikitori:n==='downloads'?{save:async(x)=>{if(!/\.(txt|md|json|html|pdf|png|docx|epub|zip)$/.test(x.filename))throw{code:'rejected_extension'};window.dashita.push(x);return{status:'saved'};}}:null};
})();