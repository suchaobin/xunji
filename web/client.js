'use strict';
(async function () {
  const $ = id => document.getElementById(id);
  const html = document.documentElement, wrap = $('wrap'), sheet = $('sheet');
  const lines = $('lines'), labels = $('labels'), actions = $('actions');
  const decoder = new TextDecoder(), encoder = new TextEncoder();
  const raw = '__WASM__';
  const data = typeof Uint8Array.fromBase64==='function' ? Uint8Array.fromBase64(raw) : (()=>{
    const bytes=atob(raw), out=new Uint8Array(bytes.length);
    for(let i=0;i<out.length;i++)out[i]=bytes.charCodeAt(i);
    return out;
  })();
  const inputs = [];
  const hints = ['例如 266,113', '按地图默认值', '实际坐标  X, Y'];
  const ns = 'http://www.w3.org/2000/svg';
  let api, compact, scale = 1, width = 944, height = 676, page = 0, modal = 0;
  let paths, captions, items, summary, boardTab = 0;
  const string = (p,n) => decoder.decode(new Uint8Array(api.memory.buffer,p,n));
  const css = c => '#' + c.toString(16).padStart(6,'0');
  const box = (el,x,y,w,h) => Object.assign(el.style, {
    left:x+'px', top:y+'px', width:w+'px', height:h+'px'
  });
  const svg = (tag,attrs) => {
    const e = document.createElementNS(ns,tag);
    for(const [key,val] of Object.entries(attrs)) e.setAttribute(key,val);
    paths.append(e);
    return e;
  };
  const find = (kind,id=0) => actions.querySelector('[data-kind="'+kind+'"][data-id="'+id+'"]');
  const redraw = () => api.render(compact ? 1 : 0);

  function measure() {
    const screen = document.body.clientWidth;
    const margin = parseFloat(getComputedStyle(document.body).paddingLeft)+parseFloat(getComputedStyle(document.body).paddingRight);
    const available = screen-margin;
    scale = Math.min(available/width, compact ? 1.26 : 1.22);
    wrap.style.width = (width*scale)+'px';
    wrap.style.height = Math.ceil((modal && compact ? 632 : height)*scale)+'px';
    sheet.style.width = width+'px'; sheet.style.height = height+'px';
    sheet.style.transform = 'scale('+scale+')';
    for(const f of inputs) if(f) f.style.fontSize=(Math.max(17,16.1/scale))+'px';
  }

  function renderForScreen() {
    compact = document.body.clientWidth < 808;
    redraw();
  }

  function activate(btn) {
    const oldModal = modal, oldPage = page, id = Number(btn.dataset.id), kind = Number(btn.dataset.kind);
    const keepFocus = btn.matches(':focus-visible');
    const requestedField = api.activate(Number(btn.dataset.index));
    redraw();
    refreshCapture();
    if(page!==oldPage || modal!==oldModal) window.scrollTo(0,0);
    if(requestedField>=0) {
      const field = inputs[requestedField];
      if(field && field.isConnected && (!compact || kind===6 || kind===7 || keepFocus)) {
        field.focus({preventScroll:true});field.select();
      }
    } else if (kind===14) {
      find(14)?.focus({preventScroll:true});
    } else if (modal && !oldModal) {
      (actions.querySelector('[data-kind="5"][aria-pressed="true"]') || find(12) || find(4))?.focus({preventScroll:true});
    } else if (keepFocus) {
      const target = oldModal&&!modal ? find(kind===13?11:4) : find(kind,id);
      if(target && !target.disabled) target.focus({preventScroll:true});
    }
  }

  function inputElement(id) {
    if(inputs[id]) return inputs[id];
    const input=document.createElement('input');
    input.type='text'; input.inputMode='text'; input.enterKeyHint='done';
    input.autocomplete='off';input.spellcheck=false;input.autocapitalize='off';
    input.maxLength=40;input.placeholder=hints[id];
    const change = () => {
      const bytes=encoder.encode(input.value.slice(0,40));
      const ptr=api.input_ptr();
      new Uint8Array(api.memory.buffer,ptr,bytes.length).set(bytes);
      api.edit(id,bytes.length);refreshCapture();redraw();
    };
    input.addEventListener('input',e=>{if(!e.isComposing)change()});
    input.addEventListener('compositionend',change);
    input.addEventListener('keydown',e=>{
      if(e.key==='Enter' && !e.isComposing) {
        e.preventDefault();
        const button=find(id===2 ? 7 : 6);
        if(button&&!button.disabled)activate(button);
        if(compact)input.blur();
      }
    });
    input.addEventListener('focus',()=>{ if(input.value) input.select(); });
    inputs[id]=input;
    return input;
  }

  function setBoardTab(id) {
    let next=find(2,id);
    if(!next) return;
    const prev=find(2,boardTab);if(prev)prev.tabIndex=-1;
    boardTab=id;next.tabIndex=0;
  }
  function onKeys(e){
    if(e.defaultPrevented || $('pick').open)return;
    if(e.key==='Escape'){
      if(find(13)) {e.preventDefault();find(13).click();return;}
      if(!modal && find(14)?.getAttribute('aria-label')==='收起大图'){
        e.preventDefault();find(14).click();return;
      }
      if(modal) {e.preventDefault();find(4)?.click();return;}
      if(page===1){e.preventDefault();find(10)?.click();}
    }
    if(page===1 && (e.ctrlKey || e.metaKey) && ['y','z'].includes(e.key.toLowerCase())){
      e.preventDefault();find(e.key.toLowerCase()==='y'||e.shiftKey ? 9:8)?.click();return;
    }
    const kind=Number(e.target.dataset.kind);
    if(![2,5].includes(kind))return;
    const columns=kind===2?8:(compact?3:4);
    const id=Number(e.target.dataset.id);
    const moves={ArrowUp:-columns,ArrowDown:columns,ArrowLeft:-1,ArrowRight:1};
    if(!(e.key in moves))return;
    e.preventDefault();
    if(e.key==='ArrowLeft' && id%columns===0 || e.key==='ArrowRight' && id%columns===columns-1)return;
    const k=id+moves[e.key];if(kind===2)setBoardTab(k);find(kind,k)?.focus();
  }
  document.addEventListener('keydown',onKeys);

  // Only cache one immutable catalog image. User-selected frames never enter this cache.
  let mapCache;
  const pointAt=$('pointAt');
  let showPoint=false, priorPoint=-1;
  function displayPoint(n) {
    if(n===priorPoint)return;
    priorPoint=n;
    pointAt.hidden=n<0;
    if(n>=0)pointAt.textContent='指向  '+(n>>>16)+', '+(n&65535);
  }
  sheet.addEventListener('pointermove', e=>{
    if(!showPoint || e.pointerType==='touch')return;
    const r=sheet.getBoundingClientRect();
    displayPoint(api.point_at((e.clientX-r.left)*width/r.width,(e.clientY-r.top)*height/r.height));
  },{passive:true});
  sheet.addEventListener('pointerleave',()=>displayPoint(-1));
  window.addEventListener('blur',()=>displayPoint(-1));
  const view = {
    begin(w,h,bg,ink,dark,pageIndex,isDialog,text,n,lx,ly,lw,lh) {
      width=w;height=h;page=pageIndex;modal=isDialog;
      displayPoint(-1);
      showPoint=lw>0 && lh>0;
      if(showPoint){box(pointAt,lx,ly,lw,lh);pointAt.style.lineHeight=lh+'px';}
      paths=document.createDocumentFragment();
      captions=document.createDocumentFragment();
      items=[];
      html.classList.toggle('night',!!dark);
      html.style.backgroundColor=css(bg);html.style.color=css(ink);
      summary=string(text,n);
      lines.setAttribute('viewBox','0 0 '+w+' '+h);
    },
    fill(x,y,w,h,r,color) {
      svg('rect',{x,y,width:w,height:h,rx:r,fill:css(color)});
    },
    shade(x,y,w,h,color,alpha) {
      svg('rect',{x,y,width:w,height:h,fill:css(color),'fill-opacity':alpha/255});
    },
    terrain(x,y,w,h,ptr,iw,ih,sx,sy,sw,sh,custom) {
      const key=ptr+'-'+iw+'-'+ih;
      let source=custom||mapCache?.key!==key?null:mapCache.source;
      if(!source) {
        source=document.createElement('canvas');
        source.width=iw;source.height=ih;
        const g=source.getContext('2d',{alpha:false});
        const img=g.createImageData(iw,ih), dst=img.data;
        const src=new Uint8Array(api.memory.buffer,ptr,iw*ih*2);
        for(let i=0,k=0;i<src.length;i+=2,k+=4){
          const n=src[i]+(src[i+1]<<8), r=n>>>11, b=n&31, gr=(n>>>5)&63;
          dst[k]=(r<<3)|(r>>>2);dst[k+1]=(gr<<2)|(gr>>>4);dst[k+2]=(b<<3)|(b>>>2);dst[k+3]=255;
        }
        g.putImageData(img,0,0);
        if(!custom) mapCache={key,source};
      }
      const container=svg('foreignObject',{x,y,width:w,height:h});
      const tile=document.createElement('canvas');
      tile.style.cssText='width:100%;height:100%;display:block';
      tile.width=2*w;tile.height=2*h;
      const g=tile.getContext('2d',{alpha:false});
      g.imageSmoothingQuality='high';
      g.drawImage(source,sx,sy,sw,sh,0,0,tile.width,tile.height);
      container.append(tile);
    },
    line(x,y,u,v,width,color) {
      svg('line',{x1:x,y1:y,x2:u,y2:v,stroke:css(color),'stroke-width':width,'stroke-linecap':'round'});
    },
    label(x,y,w,h,ptr,n,size,face,align,color) {
      const span=document.createElement('span');
      span.textContent=string(ptr,n);span.className='label';
      box(span,x,y,w,h);
      span.style.color=css(color);
      span.style.justifyContent=['flex-start','center','flex-end'][align];
      span.style.fontSize=size+'px';
      if(face!==0) span.style.fontWeight='700';
      if(face===2)span.style.fontFamily='"Segoe UI",system-ui,sans-serif';
      if(face===3)span.style.fontFamily='"KaiTi","STKaiti","Kaiti SC",serif';
      captions.append(span);
    },
    control(index,kind,id,x,y,w,h,flags,np,n,vp,vn) {
      const label=string(np,n);
      const button=kind===1?inputElement(id):document.createElement('button');
      button.setAttribute('aria-label',label);button.title=label;
      button.dataset.kind=kind;button.dataset.id=id;button.dataset.index=index;
      button.disabled=!(flags&1);
      if(kind===1){
        const val=string(vp,vn);
        button.setAttribute('aria-invalid',String(!!(flags&4)));
        button.setAttribute('aria-describedby','status');
        if(button.value!==val)button.value=val;
        box(button,x+2,y+2,w-4,h-4);
      }else{
        button.type='button';
        if(flags&2 || [2,3,5,10].includes(kind))button.setAttribute('aria-pressed',String(!!(flags&2)));
        if(kind===2)button.tabIndex=id===boardTab?0:-1;
        box(button,x,y,w,h);
        button.addEventListener('click',()=>{
          if(kind===2)setBoardTab(id);
          activate(button);
        });
      }
      items.push(button);
    },
    end() {
      lines.replaceChildren(paths);labels.replaceChildren(captions);
      // 原生输入节点要保持挂载，避免重绘打断输入法和光标。
      const previous=Array.from(actions.children);
      for(const old of previous)if(old.tagName!=='INPUT'||!items.includes(old))old.remove();
      let ref=actions.firstElementChild;
      for(const node of items) {
        if(node===ref) ref=ref.nextElementSibling;
        else actions.insertBefore(node,ref);
      }
      const placeholders=new Set(hints);
      const spans=Array.from(labels.children);
      for(const el of spans) if(placeholders.has(el.textContent)) el.remove();
      if(page===1 && !modal){
        const best=actions.querySelector('[data-kind="2"][aria-label*="第 1 个候选"]');
        if(best && !find(2,boardTab)?.getAttribute('aria-label').includes('可下'))setBoardTab(Number(best.dataset.id));
      }
      // 保留翻译后的系统字体。不同平台字宽略有差异时只缩小超出的标签。
      const widths=spans.map(el=>[el,el.offsetWidth,el.scrollWidth]);
      for(const [el,w,total] of widths){
        if(w && total>w+1)el.style.fontSize=Math.max(12,Math.floor(parseFloat(el.style.fontSize)*w/total))+'px';
      }
      measure();
      if($('status').textContent!==summary)$('status').textContent=summary;
    }
  };
  const {instance}=await WebAssembly.instantiate(data,{view});
  api=instance.exports;
  /*__PICKER__*/
  $('failure').hidden=true;
  renderForScreen();
  let prior=document.body.clientWidth;
  window.addEventListener('resize',()=>{
    if(document.body.clientWidth===prior)return;
    prior=document.body.clientWidth;
    if((prior<808)!==compact)renderForScreen();else measure();
  });
})().catch(function(error){
  document.getElementById('failure').hidden=false;
  document.getElementById('failure').textContent='当前环境未能运行本地 WebAssembly。请把完整 HTML 文件保存到设备，用新版 Edge、Chrome、Firefox 或 Safari 打开。';
  console.error(error);
});
