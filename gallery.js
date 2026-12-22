// Coordinates below use the original photographs, before fitting the canvas.
function createGallery(c, state, audio) {
  'use strict';
  const scenes = [
    ['Cây thông Giáng sinh'],
    ['Người tuyết bên hiên', 'beautiful-snowman-winter-landscape.jpg', snowman],
    ['Giáng sinh bên hồ', 'christmas-celebration-with-decorated-tree.jpg', lake],
    ['Quà dưới tán thông', 'gift-boxes-still-life.jpg', gifts],
    ['Đêm Bethlehem', 'bethlehem.webp', bethlehem],
  ];
  const byId = id => document.getElementById(id);
  const dock = byId('controlDock');
  const host = window.ipc || window.chrome?.webview;
  if (host) dock.style.bottom = Math.max(8, window.screen.height - window.screen.availHeight + 8) + 'px';
  let current = 0, requested = 0, photo, timer, closed = false;
  let t = 0, strength = 0, last = 0, dirty = true;
  const {sin, cos, PI, sqrt, pow, min, max} = Math, tau = 2 * PI;
  const pulse = x => .5 + .5 * cos(x);
  const cache = new Map();
  let seed = 1975;
  const random = () => (seed = Math.imul(1664525, seed) + 1013904223 >>> 0) / 4294967296;
  const flakes = Array.from({length:280}, () => [random(), random(), random(), random()]);
  function notify(message, duration = 1600) {
    const n = byId('notice');
    n.textContent = message;
    n.classList.add('show');
    clearTimeout(timer);
    timer = setTimeout(() => n.classList.remove('show'), duration);
  }
  function fireVolume() {
    if (audio.fireGain) audio.fireGain.gain.setTargetAtTime(photo ? 0 : .16, audio.ctx.currentTime, .1);
  }
  function updateCounter() {
    byId('counter').textContent = (current + 1) + '/' + scenes.length;
  }
  updateCounter();
  function select(i, img) {
    if (requested !== i || closed) return;
    current = i;
    photo = img;
    t = last = strength = 0;
    dirty = true;
    // Navigation never enables audio or starts effects.
    state.nightFactor = !photo && state.isNightTarget ? 1 : 0;
    state.treeDirty = true;
    state.fireIntensity = 0;
    state.lightStartMs = state.isNightTarget ? performance.now() : null;
    fireVolume();
    updateCounter();
    notify(scenes[i][0]);
  }
  // Scene 0 is the tree. Each photo uses the same ID as its native asset.
  window.receiveScene = (id, src) => {
    if (id !== requested || closed) return;
    const img = new Image();
    img.onload = () => {
      if (id !== requested) return;
      cache.set(id, img);
      if (cache.size > 2) cache.delete(cache.keys().next().value);
      select(id, img);
    };
    img.onerror = () => {
      if (requested === id) {
        notify('Không tải được ảnh. Hãy thử nền tiếp theo.', 3000);
      }
    };
    img.src = src;
  };
  function change(step) {
    requested = (requested + scenes.length + step) % scenes.length;
    if (requested === 0 || cache.has(requested)) select(requested, cache.get(requested));
    else if (host) host.postMessage('photo:' + requested);
    else window.receiveScene(requested, 'gallery/' + scenes[requested][1]);
  }
  byId('nextScene').onclick = () => change(1);
  byId('quit').onclick = () => {
    audio.stop();
    if (host) {
      closed = true;
      host.postMessage('exit');
    } else {
      requested = 0;
      window.setNightMode(false);
      select(0);
      window.close();
      notify('Đã về nền đầu tiên. Nhấn Ctrl + W để đóng thẻ.', 4500);
    }
  };
  window.addEventListener('keydown', e => {
    if (e.repeat || e.altKey || e.ctrlKey || e.metaKey) return;
    if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') change(e.key === 'ArrowRight' ? 1 : -1);
    if (e.key === 'Escape') byId('quit').click();
  });
  window.addEventListener('resize', () => dirty = true);
  // Windows forwards desktop clicks on mouse-down. Ignore a matching native
  // click if WebView2 also happens to receive that same physical gesture.
  let forwarded, forwardedAt = -Infinity;
  dock.addEventListener('click', e => {
    const target = e.target.closest('button');
    if (!e.isTrusted) { forwarded = target; forwardedAt = performance.now(); }
    else if (e.detail && forwarded === target && performance.now() - forwardedAt < 400)
      e.stopImmediatePropagation();
  }, true);
  function render(ts) {
    if (!photo) return;
    if (!dirty && (!state.isNightTarget && !strength || ts - last < 1000 / 32)) return;
    const dt = last ? min(.08, (ts - last) / 1000) : 0;
    dirty = false;
    last = ts;
    strength = min(1, max(0, strength + dt * (state.isNightTarget ? .85 : -1.5)));
    state.nightFactor = strength;
    t += dt;
    const w = photo.naturalWidth, h = photo.naturalHeight;
    const W = c.canvas.width, H = c.canvas.height;
    const scale = max(W/w,H/h);
    const x = (W/scale - w)/2, y = scenes[current][2] === bethlehem ? 0 : (H/scale - h)/2;
    c.save();
    c.setTransform(scale,0,0,scale,x*scale,y*scale);
    c.imageSmoothingEnabled = true;
    c.imageSmoothingQuality = 'high';
    c.drawImage(photo,0,0,w,h);
    if (strength > 0) {
      c.globalAlpha = strength * strength * (3 - 2 * strength);
      scenes[current][2](w,h);
    }
    c.restore();
  }

  function dot(x,y,r,color) {
    c.fillStyle = color; c.beginPath(); c.arc(x,y,r,0,tau); c.fill();
  }
  function tint(color,w,h) { c.fillStyle = color; c.fillRect(0,0,w,h); }
  function glow(x,y,r,alpha=1,rgb='255,175,66') {
    if (alpha <= 0 || r <= 0) return;
    const g = c.createRadialGradient(x,y,0,x,y,r);
    g.addColorStop(0,'rgba('+rgb+','+alpha+')');
    g.addColorStop(.28,'rgba('+rgb+','+alpha*.45+')');
    g.addColorStop(1,'rgba('+rgb+',0)');
    c.fillStyle = g;
    c.fillRect(x-r,y-r,r*2,r*2);
  }
  function star(x,y,r,amount=1,angle=0) {
    if (amount <= .01) return;
    c.save(); c.translate(x,y); c.rotate(angle);
    c.globalAlpha *= amount;
    glow(0,0,r*1.6,.7);
    c.fillStyle = '#fff6c1';
    c.beginPath();
    for (let i=0;i<16;i++) {
      const a = i*PI/8, len = r*(i%2 ? .068 : i%4 ? .39 : i%8 ? 1 : .77);
      c.lineTo(cos(a)*len,sin(a)*len);
    }
    c.closePath(); c.fill();
    dot(0,0,r*.098,'#fff');
    c.restore();
  }
  function lamps(points, radius, rate=2) {
    c.save(); c.globalCompositeOperation = 'screen';
    points.forEach(([x,y,size=1],i) => {
      const a = pulse(t*(rate + i%4*.27)+i*2.36);
      glow(x,y,radius*size*(.72+.35*a),.25+.55*a);
      star(x,y,radius*size*.46,a*a,.25*sin(t+i));
    });
    c.restore();
  }
  function snow(w,h,n,r,velocity=1) {
    for(let i=0;i<n;i++) {
      const [u,v,d,p] = flakes[i];
      const x = u*w + sin(t*(.5+p*.53)+p*19)*r*7;
      const y = (v + t*(.024+.06*d)*velocity) % 1 * (h+2*r)-r;
      dot(x,y,r*(.16+d*d*.84),'rgba(241,250,255,'+(.3+.5*p)+')');
    }
  }

  function bethlehem(w,h) {
    const rise = x => { x = min(1,max(0,x)); return x*x*(3-2*x); };
    const light = rise((t-.55)/1.95), warmth = rise((t-1.95)/1.36);
    const breath = .86 + .14*sin(t*1.65);
    c.save();
    c.scale(w/2048,h/1152);
    c.globalCompositeOperation = 'screen';
    // Apex and manger in the source painting.
    const sx=1103, sy=71, mx=1196, my=590;
    c.save();
    c.translate(sx,sy);
    c.rotate(-Math.atan2(mx-sx,my-sy));
    const length=Math.hypot(mx-sx,my-sy);
    if (light>0) {
      const reach = (length+126)*light;
      const beam=c.createLinearGradient(0,0,0,reach);
      beam.addColorStop(0,'#f5faff');
      beam.addColorStop(.44,'#ffe8ac');
      beam.addColorStop(.78,'#ffd887');
      beam.addColorStop(1,'#ffb85700');
      c.fillStyle=beam;
      const alpha=c.globalAlpha;
      for(let i=-36;i<=36;i++){
        const dx=light*(i*4.1+6*sin(t*.57+i*.7));
        c.globalAlpha=alpha*breath*light*(.009+.014*pulse(i*3.41+t*.87))*pow(1-Math.abs(i)/37,1.5);
        c.beginPath(); c.moveTo(0,0);
        c.lineTo(dx-42*light,reach);c.lineTo(dx+42*light,reach);c.fill();
      }
    }
    c.restore();
    glow(mx,my,218,.35*warmth*breath,'255,173,62');
    glow(mx,607,97,.23*warmth,'255,218,137');
    glow(1173,396,84,.28+.08*sin(5*t)+.04*sin(11*t));
    for(let i=0;i<98;i++){
      const [u,v,d,p]=flakes[i], k=(v+t*(.055+.045*p))%1;
      const a=rise((light-k)*6)*sin(PI*k)*pulse(i+t*(1.4+d*2));
      if (a<.03) continue;
      const x=sx+(mx-sx)*k+(u-.5)*(34+214*k)+6*sin(i+t), y=sy+(my-sy)*k;
      dot(x,y,.6+d*1.6,'rgba(255,238,179,'+a+')');
      if (i%6===0) star(x,y,5+d*4,a);
    }
    for(const [i,[x,y,r]] of [[734,83,7],[854,116,10],[936,49,6],[986,95,9],[1027,41,6],
      [1176,36,8],[1219,86,10],[1326,63,7],[1456,140,8],[1555,54,6],[1813,164,8],
      [1083,617,8],[1147,549,5],[1254,547,6],[1300,628,9],[1172,664,5]].entries()){
      const a=pulse(2.9*i+t*(1.35+.23*(i%5)));
      star(x,y,r*(.6+.6*a),(.18+.82*a*a)*(i<11 ? 1 : warmth),.13*sin(t+i));
    }
    glow(1675,71,54,.22*pulse(2*t),'192,216,255');
    c.translate(sx,sy);
    const size=(.94+.06*sin(t*2.1)+.22*Math.exp(-((t-1.12)**2)*6))*rise(t/.84);
    c.scale(size,size);
    glow(0,0,155,.39*breath,'188,216,255');
    glow(0,0,73,.81,'241,244,255');
    glow(0,0,26,1,'255,255,255');
    for(let i=0;i<8;i++){
      const r=[65,43,91,42,110,42,90,43][i];
      const ray=c.createLinearGradient(0,0,0,-r);
      ray.addColorStop(0,'white');ray.addColorStop(.4,'#f3faffea');ray.addColorStop(1,'#ceeaff00');
      c.fillStyle=ray;
      c.beginPath();c.moveTo(-5,0);c.quadraticCurveTo(-1,-11,0,-r);
      c.quadraticCurveTo(1,-11,5,0);c.fill();c.rotate(PI/4);
    }
    dot(0,0,6,'white');c.restore();
  }

  function snowman(w,h) {
    tint('rgba(5,24,63,.29)',w,h);
    c.save(); c.globalCompositeOperation='screen';
    glow(1068,529,173+14*sin(4*t),.67+.09*sin(8*t));
    glow(540,366,91,.54+.15*cos(2*t));
    glow(1376,419,43,.35*pulse(2*t),'255,123,97');
    c.restore();
    lamps([[1066,525,1.3],[540,364],[1632,419],[1926,454],[1545,468],[2019,445],
      [110,418],[85,429],[154,424],[196,434],[227,442],[276,416],[305,402],[418,499],[253,501],[513,504]],48);
    snow(w,h,280,4.4,1.18);
  }
  // Side-on reindeer. Opposite leg pairs alternate, with the harness
  // attached at shoulder height and the sleigh following the same arc.
  function reindeer(x,y,phase) {
    c.save(); c.translate(x,y); c.lineWidth=1.75;
    c.beginPath(); c.ellipse(0,0,11,4.5,-.12,0,tau); c.fill();
    c.beginPath(); c.moveTo(5,0); c.lineTo(11,-12); c.lineTo(18,-10); c.lineTo(18,-8);
    c.lineTo(13,-8); c.lineTo(10,0); c.fill();
    c.beginPath(); c.moveTo(-9,-2); c.lineTo(-14,-5); c.lineTo(-11,0); c.fill();
    for (const s of [-1,1]) {
      for(const p of [-1,1]) {
        const reach=sin(phase)*p, knee=4+reach*2;
        c.beginPath(); c.moveTo(7*s,1); c.lineTo(s*(7+reach*4),knee);
        c.lineTo(s*(11+reach*6),knee+4-2*reach); c.stroke();
      }
      c.lineWidth=1;
      c.beginPath(); c.moveTo(12,-11); c.lineTo(9+s*2,-14); c.lineTo(7+s*2,-19);
      c.moveTo(9+s*2,-14); c.lineTo(5+s*2,-15); c.lineTo(3+s*2,-18); c.stroke();
      c.lineWidth=1.75;
    }
    c.restore();
  }
  function sleigh(w) {
    const progress = (t%32)/14;
    if (progress>1) return;
    c.save();
    c.translate(-335+(w+470)*progress,329-220*sin(PI*progress)+10*sin(t*1.5));
    c.save();
    c.globalCompositeOperation='screen';
    c.scale(1,.59);
    glow(113,-16,465,.28,'138,191,214');
    c.restore();
    c.scale(1.14,1.14);
    c.fillStyle=c.strokeStyle='#01040a'; c.lineCap='round';
    c.globalAlpha *= min(.96, progress*12, (1-progress)*12);
    c.beginPath(); c.moveTo(-42,-13); c.quadraticCurveTo(-28,-2,9,-6);
    c.lineTo(20,-11); c.quadraticCurveTo(17,9,-31,5); c.closePath(); c.fill();
    dot(-28,-14,10,'#060c12'); dot(-9,-15,8,'#060c12'); dot(-7,-23,5,'#060c12');
    c.beginPath(); c.moveTo(-13,-25); c.lineTo(-20,-31); c.lineTo(-6,-29); c.lineTo(-2,-24); c.fill();
    dot(-20,-31,2,'#060c12');
    c.lineWidth=2; c.beginPath(); c.moveTo(-36,9); c.lineTo(14,9); c.quadraticCurveTo(27,9,24,2);
    c.moveTo(-24,4); c.lineTo(-22,9); c.moveTo(7,2); c.lineTo(9,9); c.stroke();
    c.lineWidth=1; c.beginPath(); c.moveTo(-6,-14);
    for(let j=0;j<5;j++) {
      const x=52+j*46, y=-9-4*j+2*sin(t*5+j);
      c.quadraticCurveTo(x-21,y+9,x,y);
    }
    c.stroke();
    for(let j=0;j<5;j++) reindeer(52+j*46,-9-4*j+2*sin(t*5+j),t*6+j);
    for(const when of [3.2,5.1,9.6,11.1]) {
      const a = t%32-when;
      if(a>0 && a<1.9) {
        c.save(); c.globalAlpha*=1-a/1.9;
        c.translate(-22-a*120,6+52*a*a); c.rotate(a*3); c.fillRect(-4,-4,8,8);
        c.fillStyle='#ffc067'; c.fillRect(-.7,-4,1.4,8); c.restore();
      }
    }
    c.restore();
  }
  function lake(w,h) {
    // The lake begins at row 883. Perturb only the reflected light.
    for(let i=885;i<h;i+=5) {
      const dx=sin(i*.081+t*2.1)*(1.3+(i-885)*.009);
      c.drawImage(photo,5,i,w-10,5,5+dx,i,w-10,5);
    }
    c.save(); c.globalCompositeOperation='screen';
    glow(1006,199,202,.41+.09*sin(t*2));
    star(1006,199,68+9*sin(t*2),.94); star(1006,199,45,.62,t*.31);
    for(let i=0;i<164;i++) {
      const [u,v,d,p]=flakes[i], level=sqrt(v), a=pulse(t*(1.7+p)+i*5);
      const x=1005+(u-.5)*372*level, y=312+level*477;
      glow(x,y,10+13*d,.15+.63*a);
      star(x,y,4+d*11,a*a);
    }
    for(let i=0;i<86;i++) {
      const [u,v,d]=flakes[i];
      star(u*w,v*487,3+5*d,pow(pulse(i+1.4*t),4));
    }
    glow(1014,901,115,.21*pulse(t*2)); c.restore();
    sleigh(w);
    snow(w,h,118,2.6,.67);
  }

  function gifts(w,h) {
    tint('rgba(34,3,20,.17)',w,h);
    lamps([[396,347],[672,276],[745,435],[1217,289],[1473,363],[1038,132],
      [440,793],[626,988],[782,938],[865,1065],[1101,855],[1325,679],[1539,808],[1660,644]],85,2.35);
    c.save(); c.globalCompositeOperation='screen';
    for (const [x,y,r] of [[749,665,271],[1418,557,168]]) {
      glow(x,y+218,r,.35*pulse(t*1.9));
      for(let i=0;i<73;i++) {
        const [u,v,d,p]=flakes[i], age=(v+t*(.07+.12*d))%1;
        const px=x+(u-.5)*r*(1.4+age)+28*sin(t+i), py=y-455*age;
        const a=sin(PI*age)*pulse(i+t*4);
        glow(px,py,13,a*.65);
        star(px,py,4+10*p,a,t*.48);
      }
    }
    c.restore();
  }
  return {
    render,
    get active(){ return Boolean(photo); },
    get closed(){ return closed; },
    toggle(enabled) {
      if (enabled) t = 0;
      else strength = 0;
      state.treeDirty = true;
      dirty = true;
      if (window.ipc) window.ipc.postMessage(enabled ? 'night:1' : 'night:0');
      queueMicrotask(fireVolume);
    }
  };
}

