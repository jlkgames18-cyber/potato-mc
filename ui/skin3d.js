"use strict";
// Skin tools: procedural skin painter + lightweight WebGL viewer (Three.js, Lambert, 30 fps cap).
const Skin3D = (() => {
  const DEFAULT_COLORS = { skin: "#e2b48c", hair: "#4a3020", eyes: "#3b6fb6", shirt: "#c9852f", pants: "#3d4f8a", shoes: "#3a2a22" };

  function hex(h) {
    const n = parseInt(h.slice(1), 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }
  function shade(h, f) {
    const c = hex(h).map((v) => Math.max(0, Math.min(255, Math.round(v * f))));
    return `rgb(${c[0]},${c[1]},${c[2]})`;
  }

  function faces(u, v, w, h, d) {
    return {
      top: [u + d, v, w, d], bottom: [u + d + w, v, w, d],
      right: [u, v + d, d, h], front: [u + d, v + d, w, h],
      left: [u + d + w, v + d, d, h], back: [u + 2 * d + w, v + d, w, h],
    };
  }

  function paintDefault(colors, slim) {
    const c = Object.assign({}, DEFAULT_COLORS, colors || {});
    const cv = document.createElement("canvas");
    cv.width = cv.height = 64;
    const g = cv.getContext("2d");
    g.imageSmoothingEnabled = false;
    const fill = (r, col) => { g.fillStyle = col; g.fillRect(r[0], r[1], r[2], r[3]); };
    const box = (u, v, w, h, d, col) => {
      const f = faces(u, v, w, h, d);
      for (const k in f) fill(f[k], k === "top" ? shade(col, 1.12) : k === "bottom" ? shade(col, 0.78) : k === "front" ? col : shade(col, 0.92));
      return f;
    };
    const hd = box(0, 0, 8, 8, 8, c.skin);
    fill([hd.top[0], hd.top[1], 8, 8], c.hair);
    fill([hd.back[0], hd.back[1], 8, 8], c.hair);
    for (const k of ["left", "right"]) fill([hd[k][0], hd[k][1], 8, 3], c.hair);
    fill([hd.front[0], hd.front[1], 8, 2], c.hair);
    fill([hd.front[0], hd.front[1] + 2, 1, 1], c.hair);
    fill([hd.front[0] + 7, hd.front[1] + 2, 1, 1], c.hair);
    const fx = hd.front[0], fy = hd.front[1];
    fill([fx + 1, fy + 4, 2, 1], "#ffffff"); fill([fx + 5, fy + 4, 2, 1], "#ffffff");
    fill([fx + 2, fy + 4, 1, 1], c.eyes); fill([fx + 5, fy + 4, 1, 1], c.eyes);
    fill([fx + 3, fy + 6, 2, 1], shade(c.skin, 0.7));
    box(16, 16, 8, 12, 4, c.shirt);
    const aw = slim ? 3 : 4;
    for (const [u, v] of [[40, 16], [32, 48]]) {
      const f = box(u, v, aw, 12, 4, c.skin);
      fill(f.top, shade(c.shirt, 1.1));
      for (const k of ["front", "back", "left", "right"]) fill([f[k][0], f[k][1], f[k][2], 4], c.shirt);
    }
    for (const [u, v] of [[0, 16], [16, 48]]) {
      const f = box(u, v, 4, 12, 4, c.pants);
      fill(f.bottom, c.shoes);
      for (const k of ["front", "back", "left", "right"]) fill([f[k][0], f[k][1] + 9, f[k][2], 3], c.shoes);
    }
    const img = g.getImageData(0, 0, 64, 64), d = img.data;
    for (let i = 0; i < d.length; i += 4) {
      if (d[i + 3] === 0) continue;
      const x = (i >> 2) % 64, y = (i >> 2) >> 6;
      const n = (((x * 73856093) ^ (y * 19349663)) & 15) - 8;
      d[i] = Math.max(0, Math.min(255, d[i] + n));
      d[i + 1] = Math.max(0, Math.min(255, d[i + 1] + n));
      d[i + 2] = Math.max(0, Math.min(255, d[i + 2] + n));
    }
    g.putImageData(img, 0, 0);
    return cv;
  }

  function makeBox(w, h, d, u, v, inf, mat) {
    const x = w / 2 + inf, y = h / 2 + inf, z = d / 2 + inf;
    const R = (tx, ty, tw, th) => [tx / 64, 1 - ty / 64, (tx + tw) / 64, 1 - (ty + th) / 64];
    const F = [
      [[[-x, y, z], [x, y, z], [x, -y, z], [-x, -y, z]], R(u + d, v + d, w, h)],
      [[[x, y, -z], [-x, y, -z], [-x, -y, -z], [x, -y, -z]], R(u + 2 * d + w, v + d, w, h)],
      [[[-x, y, -z], [-x, y, z], [-x, -y, z], [-x, -y, -z]], R(u, v + d, d, h)],
      [[[x, y, z], [x, y, -z], [x, -y, -z], [x, -y, z]], R(u + d + w, v + d, d, h)],
      [[[-x, y, -z], [x, y, -z], [x, y, z], [-x, y, z]], R(u + d, v, w, d)],
      [[[-x, -y, z], [x, -y, z], [x, -y, -z], [-x, -y, -z]], R(u + d + w, v, w, d)],
    ];
    const pos = [], uv = [], idx = [];
    F.forEach(([c, r], i) => {
      c.forEach((p) => pos.push(...p));
      uv.push(r[0], r[1], r[2], r[1], r[2], r[3], r[0], r[3]);
      const b = i * 4;
      idx.push(b, b + 3, b + 2, b, b + 2, b + 1);
    });
    const geo = new THREE.BufferGeometry();
    geo.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    geo.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
    geo.setIndex(idx);
    geo.computeVertexNormals();
    return new THREE.Mesh(geo, mat);
  }

  function createViewer(canvas) {
    let renderer;
    try {
      renderer = new THREE.WebGLRenderer({ canvas, antialias: false, alpha: true, powerPreference: "low-power" });
    } catch (e) {
      return null;
    }
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 1.5));
    const scene = new THREE.Scene();
    const cam = new THREE.PerspectiveCamera(30, 1, 1, 300);
    cam.position.set(0, 17, 78);
    cam.lookAt(0, 16, 0);
    scene.add(new THREE.AmbientLight(0xffffff, 0.85));
    const sun = new THREE.DirectionalLight(0xffffff, 0.55);
    sun.position.set(1, 2, 3);
    scene.add(sun);
    const root = new THREE.Group();
    scene.add(root);
    const floor = new THREE.Mesh(new THREE.CircleGeometry(15, 32), new THREE.MeshBasicMaterial({ color: 0xe8b04a, transparent: true, opacity: 0.14 }));
    floor.rotation.x = -Math.PI / 2;
    floor.position.y = 0.05;
    scene.add(floor);

    let model = null, tex = null, parts = null;
    let rotY = 0.5, drag = false, lastX = 0, active = false, raf = 0, last = 0, mx = 0;
    let animate = true;

    function disposeModel() {
      if (!model) return;
      root.remove(model);
      model.traverse((o) => { if (o.geometry) o.geometry.dispose(); if (o.material) o.material.dispose(); });
      if (tex) tex.dispose();
      model = null;
    }

    function setSkin(src, slim) {
      disposeModel();
      tex = new THREE.CanvasTexture(src);
      tex.magFilter = THREE.NearestFilter;
      tex.minFilter = THREE.NearestFilter;
      tex.generateMipmaps = false;
      const base = new THREE.MeshLambertMaterial({ map: tex, side: THREE.DoubleSide, alphaTest: 0.5 });
      const over = new THREE.MeshLambertMaterial({ map: tex, side: THREE.DoubleSide, transparent: true, alphaTest: 0.1 });
      const g = new THREE.Group();
      const add = (grp, w, h, d, u, v, oy, ou, ov) => {
        const m = makeBox(w, h, d, u, v, 0, base); m.position.y = oy;
        const o = makeBox(w, h, d, ou, ov, 0.45, over); o.position.y = oy;
        grp.add(m, o);
        g.add(grp);
        return grp;
      };
      const aw = slim ? 3 : 4;
      const head = add(new THREE.Group(), 8, 8, 8, 0, 0, 4, 32, 0); head.position.y = 24;
      const body = add(new THREE.Group(), 8, 12, 4, 16, 16, 0, 16, 32); body.position.y = 18;
      const rArm = add(new THREE.Group(), aw, 12, 4, 40, 16, -6, 40, 32); rArm.position.set(-(4 + aw / 2), 24, 0);
      const lArm = add(new THREE.Group(), aw, 12, 4, 32, 48, -6, 48, 48); lArm.position.set(4 + aw / 2, 24, 0);
      const rLeg = add(new THREE.Group(), 4, 12, 4, 0, 16, -6, 0, 32); rLeg.position.set(-2, 12, 0);
      const lLeg = add(new THREE.Group(), 4, 12, 4, 16, 48, -6, 0, 48); lLeg.position.set(2, 12, 0);
      parts = { head, body, rArm, lArm, rLeg, lLeg };
      model = g;
      root.add(model);
      pose(0);
      render();
    }

    function resize() {
      const w = canvas.clientWidth || canvas.width, h = canvas.clientHeight || canvas.height;
      renderer.setSize(w, h, false);
      cam.aspect = w / h;
      cam.updateProjectionMatrix();
    }

    function pose(t) {
      if (!parts) return;
      const s = animate ? Math.sin(t * 2.2) : 0;
      parts.rArm.rotation.x = s * 0.35;
      parts.lArm.rotation.x = -s * 0.35;
      parts.rLeg.rotation.x = -s * 0.4;
      parts.lLeg.rotation.x = s * 0.4;
      parts.rArm.rotation.z = 0.04;
      parts.lArm.rotation.z = -0.04;
      parts.head.rotation.y = animate ? mx * 0.6 : 0;
      parts.head.rotation.x = animate ? Math.sin(t * 1.1) * 0.05 : 0;
      parts.body.position.y = 18 + (animate ? Math.sin(t * 4.4) * 0.12 : 0);
    }

    function render() {
      root.rotation.y = rotY;
      renderer.render(scene, cam);
    }

    function frame(ts) {
      raf = requestAnimationFrame(frame);
      if (ts - last < 33) return;
      last = ts;
      if (!drag && animate) rotY += 0.006;
      pose(ts / 1000);
      render();
    }

    canvas.addEventListener("pointerdown", (e) => { drag = true; lastX = e.clientX; canvas.setPointerCapture(e.pointerId); });
    canvas.addEventListener("pointerup", () => { drag = false; });
    canvas.addEventListener("pointermove", (e) => {
      const r = canvas.getBoundingClientRect();
      mx = ((e.clientX - r.left) / r.width - 0.5) * 2;
      if (drag) { rotY += (e.clientX - lastX) * 0.012; lastX = e.clientX; if (!animate || !active) render(); }
    });
    canvas.addEventListener("pointerleave", () => { mx = 0; });

    return {
      setSkin,
      resize,
      setAnimate(v) { animate = v; pose(0); render(); },
      start() { if (active) return; active = true; resize(); last = 0; raf = requestAnimationFrame(frame); },
      stop() { active = false; cancelAnimationFrame(raf); },
    };
  }

  return { DEFAULT_COLORS, paintDefault, createViewer };
})();
