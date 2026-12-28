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
  window.claude={use:async(n)=>n==='db'?{collection:(c)=>q(c),doc}:n==='downloads'?{save:async(x)=>{window.dashita.push(x);return{status:'saved'};}}:null};
})();