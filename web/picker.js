// Web host only. Rust owns all recognition, confidence checks and session changes.
// A capture can only start through one of the visible source buttons below.
const picker=$('pick'), preview=$('preview'), boxArea=$('previewArea'), mark=$('selection');
const choose=$('choose'), stage=$('stage'), fileInput=$('imageFile');
const share=$('shareWindow'), fileButton=$('localImage'), confirm=$('confirmArea');
let capture=null;
const clearCanvas=c=>{if(c){c.width=1;c.height=1;}};
function freeCapture(){
  const c=capture;capture=null;
  if(!c)return;
  clearInterval(c.timer);
  if(c.stream) for(const t of c.stream.getTracks())t.stop();
  if(c.video){c.video.pause();c.video.srcObject=null;}
  if(c.bitmap)c.bitmap.close();
  clearCanvas(c.buffer);clearCanvas(preview);
  if(picker.open)picker.close();
  fileInput.value='';mark.hidden=true;
}
function endCapture(reason=0){
  if(!capture)return;
  api.scan_end(reason);freeCapture();redraw();
  find(11)?.focus({preventScroll:true});
}
function refreshCapture(){
  const mode=api.scan_state();
  if(!mode){freeCapture();return;}
  if(mode>2 || capture)return;
  const available=!!navigator.mediaDevices?.getDisplayMedia;
  capture={live:mode===2,board:page===1,map:!!api.replacing_map(),stream:null,buffer:document.createElement('canvas')};
  $('pickTitle').textContent=mode===2?'选择连续识别窗口':'选择画面来源';
  choose.hidden=false;stage.hidden=true;picker.classList.remove('wide');
  $('pickerError').textContent='';
  $('pickerHint').textContent= !available
    ? (mode===2?'当前浏览器不支持屏幕共享，请返回选单次识别打开本地截图。':'当前浏览器不支持屏幕共享，可以打开本地图片。')
    : mode===2?'关闭页面、页面隐藏或停止共享时，连续识别也会停止。':'单次识别完成即停止共享。也可以直接打开一张本地截图。';
  share.disabled=!available;fileButton.hidden=mode===2;fileButton.disabled=false;
  $('sourceMessage').textContent=capture.map?'请选你有权使用的完整底图。框选的底图仅留在本页内存，恢复坐标图或关闭页面后清除。':'建议只共享需要的窗口。浏览器会提供所选画面供预览，框选后只分析框内内容，不采集声音、不存图、不上传。';
  picker.showModal();
}
function resizePreview(){
  const c=capture;
  if(!c || stage.hidden)return;
  const scale=c.full?1:Math.min(1,(innerWidth*.96-38)/c.w,Math.max(98,innerHeight*.96-254)/c.h);
  boxArea.style.width=Math.max(1,Math.round(c.w*scale))+'px';
  boxArea.style.height=Math.max(1,Math.round(c.h*scale))+'px';
  $('stretch').textContent=c.full?'适应窗口':'原始大小';
  if(c.rect)drawMark(c);
}
function showSource(c,source,w,h){
  if(c!==capture)return;
  if(!(w>0&&h>0&&w<=12000&&h<=12000&&w*h<=40000000))throw new Error('size');
  Object.assign(c,{source,w,h,full:false,rect:null});
  const down=Math.min(1,3840/w,2160/h);
  preview.width=Math.round(w*down);preview.height=Math.round(h*down);
  preview.getContext('2d',{alpha:false}).drawImage(source,0,0,preview.width,preview.height);
  $('pickTitle').textContent=c.map?'框选小地图底图':c.board?'框选慈心棋盘':'框选抓鬼坐标';
  $('areaHelp').textContent=c.map?'只框完整的地图地形，去掉标题、边框、坐标栏和按钮。':c.board?'沿棋盘外沿拖选完整的 8 × 8 格，尽量去掉四周装饰。':'请只框一组数字和逗号。网页沿用所选地图和类型。';
  $('areaInfo').textContent='在上方拖出选框';
  $('allMap').hidden=!(c.map && c.bitmap && !c.stream && api.area_ok(w,h));
  choose.hidden=true;stage.hidden=false;
  picker.classList.add('wide');mark.hidden=true;confirm.disabled=true;
  resizePreview();
}
share.addEventListener('click',async()=>{
  const c=capture;
  if(!c || c.waiting || !navigator.mediaDevices?.getDisplayMedia)return;
  share.disabled=fileButton.disabled=c.waiting=true;
  $('pickerError').textContent='';
  try{
    const media=await navigator.mediaDevices.getDisplayMedia({
      video:{displaySurface:'window',frameRate:{ideal:2,max:4}},audio:false,
      selfBrowserSurface:'exclude',surfaceSwitching:'exclude'
    });
    if(c!==capture){for(const tr of media.getTracks())tr.stop();return;}
    c.stream=media;
    if(document.hidden){endCapture(5);return;}
    const track=media.getVideoTracks()[0];
    if(!track||track.readyState==='ended')throw new Error('ended');
    track.addEventListener('ended',()=>{if(capture===c)endCapture(1);},{once:true});
    const video=document.createElement('video');
    video.muted=true;video.playsInline=true;video.srcObject=media;c.video=video;
    await video.play();
    if(c!==capture)return;
    showSource(c,video,video.videoWidth,video.videoHeight);
  }catch(_){
    if(c===capture){
      if(c.stream){endCapture(3);return;}
      share.disabled=fileButton.disabled=c.waiting=false;
      $('pickerError').textContent='未开始共享。可重试或取消返回。';
    }
  }
});
fileButton.addEventListener('click',()=>{if(capture&&!capture.live)fileInput.click();});
fileInput.addEventListener('change',async()=>{
  const c=capture,f=fileInput.files[0];
  if(!f || !c || c.live || c.waiting)return;
  fileInput.value='';
  if(!/^image\/(png|jpeg|bmp|webp)$/.test(f.type)||f.size>32*1024*1024){
    $('pickerError').textContent='请选择 32 MB 以内的 PNG、JPG、BMP 或 WebP。';return;
  }
  c.waiting=share.disabled=fileButton.disabled=true;
  try{
    const image=await createImageBitmap(f);
    if(c!==capture){image.close();return;}
    c.bitmap=image;showSource(c,image,image.width,image.height);
  }catch(_){
    if(c!==capture)return;
    if(c.bitmap){c.bitmap.close();c.bitmap=null;}
    c.waiting=fileButton.disabled=false;share.disabled=!navigator.mediaDevices?.getDisplayMedia;
    $('pickerError').textContent='图片过大或格式无法解码，请换一张截图。';
  }
});
function positionAt(e,c){
  const r=boxArea.getBoundingClientRect();
  const scale=(x,w,n)=>Math.max(0,Math.min(n,Math.round(x*n/w)));
  return [scale(e.clientX-r.left,r.width,c.w),scale(e.clientY-r.top,r.height,c.h)];
}
function drawMark(c){
  const {x,y,w,h}=c.rect;
  Object.assign(mark.style,{left:100*x/c.w+'%',top:100*y/c.h+'%',width:100*w/c.w+'%',height:100*h/c.h+'%'});
  mark.hidden=false;
  const ok=!!api.area_ok(w,h);mark.classList.toggle('valid',ok);
  confirm.disabled=!ok || c.drag!=null;
  $('areaInfo').textContent=w+' × '+h+(ok?' 像素':(c.map?' · 请框完整小地图':c.board?' · 需框全正方形棋盘':' · 请只选坐标行'));
}
function drag(e,final=false){
  const c=capture;
  if(!c||c.drag!==e.pointerId)return;
  const [a,b]=c.anchor,[x,y]=positionAt(e,c);
  c.rect={x:Math.min(x,a),y:Math.min(y,b),w:Math.abs(x-a),h:Math.abs(y-b)};
  if(final)c.drag=null;
  drawMark(c);
}
boxArea.addEventListener('pointerdown',e=>{
  const c=capture;
  if(!c || c.drag!=null || e.button!==0 || stage.hidden)return;
  e.preventDefault();boxArea.setPointerCapture(e.pointerId);
  c.drag=e.pointerId;c.anchor=positionAt(e,c);drag(e);
});
boxArea.addEventListener('pointermove',e=>drag(e));
boxArea.addEventListener('pointerup',e=>drag(e,true));
boxArea.addEventListener('pointercancel',()=>{
  if(capture){capture.drag=null;capture.rect=null;mark.hidden=true;confirm.disabled=true;}
});
$('stretch').addEventListener('click',()=>{if(capture){capture.full=!capture.full;resizePreview();}});
$('allMap').addEventListener('click',()=>{
  const c=capture;
  if(!c?.map || !c.bitmap || c.stream || c.drag!=null || !api.area_ok(c.w,c.h))return;
  c.rect={x:0,y:0,w:c.w,h:c.h};drawMark(c);
});
$('cancelArea').addEventListener('click',()=>endCapture(0));
picker.addEventListener('cancel',e=>{e.preventDefault();endCapture(0);});
function sample(c){
  if(capture!==c || !c.rect)return;
  if(c.video && (c.w!==c.video.videoWidth || c.h!==c.video.videoHeight)){endCapture(4);return;}
  if(c.stream && (c.stream.getVideoTracks()[0]?.readyState!=='live'||c.stream.getVideoTracks()[0]?.muted)){
    endCapture(1);return;
  }
  try{
    const {x,y,w,h}=c.rect;
    if(!api.area_ok(w,h)){endCapture(3);return;}
    const dst=c.buffer;
    if(dst.width!==w || dst.height!==h){dst.width=w;dst.height=h;}
    const g=dst.getContext('2d',{willReadFrequently:true,alpha:false});
    g.drawImage(c.source,x,y,w,h,0,0,w,h);
    const pixels=g.getImageData(0,0,w,h).data;
    g.clearRect(0,0,w,h);
    const ptr=api.frame_ptr(w,h);
    if(!ptr)throw new Error('size');
    new Uint8Array(api.memory.buffer,ptr,pixels.length).set(pixels);
    const changed=api.frame_commit(w,h);
    if(api.scan_state()===0)freeCapture();
    if(changed)redraw();
  }catch(_){endCapture(3);}
}
confirm.addEventListener('click',()=>{
  const c=capture;
  if(!c||!c.rect||confirm.disabled)return;
  picker.close();stage.hidden=true;clearCanvas(preview);
  sample(c);
  if(capture===c && c.live)c.timer=setInterval(()=>sample(c),1500);
  window.scrollTo(0,0);(find(13)||find(11))?.focus({preventScroll:true});
});
window.addEventListener('resize',resizePreview);
window.addEventListener('pagehide',()=>{if(capture){api.scan_end(5);freeCapture();}});
window.addEventListener('pageshow',e=>{if(e.persisted)redraw();});
document.addEventListener('visibilitychange',()=>{
  if(document.hidden&&capture?.stream)endCapture(5);
});
document.addEventListener('keydown',e=>{
  if(!e.defaultPrevented&&e.key==='Escape'&&capture&&!picker.open){e.preventDefault();endCapture(1);}
});
