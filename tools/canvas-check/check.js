// Injected into each rendered artboard: reports clipped text, colliding text and unresolved {{holes}}.
(function () {
  function run() {
    var out = { clipped: [], overlap: [], truncated: [], holes: [] };
    var props = {}; try { props = JSON.parse(document.querySelector('[data-dc-script]').getAttribute('data-props')); } catch (e) {}
    var pw = props.$preview && props.$preview.width;
    var root = null;
    var all = document.body.querySelectorAll('*');
    for (var i = 0; i < all.length; i++) { var r = all[i].getBoundingClientRect(); if (pw && Math.abs(r.width - pw) < 2 && all[i].tagName !== 'X-DC') { root = all[i]; break; } }
    if (!root) root = document.body;
    var rootR = root.getBoundingClientRect();
    function hidden(el) {
      for (var e = el; e && e !== document.body; e = e.parentElement) {
        if (e.getAttribute && e.getAttribute('aria-hidden') === 'true') return true;
        var cs = getComputedStyle(e);
        if (cs.display === 'none' || cs.visibility === 'hidden' || parseFloat(cs.opacity) < 0.05) return true;
      }
      return false;
    }
    function txt(s) { return s.replace(/\s+/g, ' ').trim().slice(0, 40); }
    var walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, null), n, items = [];
    while ((n = walker.nextNode())) {
      if (!n.nodeValue.trim()) continue;
      var p = n.parentElement; if (!p || /^(SCRIPT|STYLE|TEXTAREA|OPTION)$/.test(p.tagName) || hidden(p)) continue;
      if (/\{\{/.test(n.nodeValue)) out.holes.push(txt(n.nodeValue));
      var range = document.createRange(); range.selectNodeContents(n);
      var rects = Array.prototype.slice.call(range.getClientRects()).filter(function (r) { return r.width > 1 && r.height > 1; });
      if (!rects.length) continue;
      items.push({ node: n, el: p, rects: rects, t: txt(n.nodeValue) });
    }
    // Clipping: text outside its nearest clipping (overflow hidden/clip) ancestor.
    items.forEach(function (it) {
      for (var a = it.el; a; a = a.parentElement) {
        var cs = getComputedStyle(a);
        var ox = cs.overflowX, oy = cs.overflowY;
        if (ox === 'visible' && oy === 'visible' && a !== root) { if (a === root) break; continue; }
        if (/auto|scroll/.test(ox + oy) && a !== root) return;
        if (cs.textOverflow === 'ellipsis') return; // ellipsis is intended truncation
        var ar = a.getBoundingClientRect();
        for (var k = 0; k < it.rects.length; k++) {
          var r = it.rects[k];
          var cut = Math.max(ar.left - r.left, r.right - ar.right, ar.top - r.top, r.bottom - ar.bottom);
          if (cut > 2) { out.clipped.push({ t: it.t, by: Math.round(cut) }); return; }
        }
        if (a === root) return;
        return;
      }
    });
    // Ellipsis truncation (often intended; reported for review).
    Array.prototype.forEach.call(root.querySelectorAll('*'), function (e) {
      if (getComputedStyle(e).textOverflow === 'ellipsis' && e.scrollWidth > e.clientWidth + 1 && !hidden(e)) out.truncated.push(txt(e.textContent));
    });
    // Collisions between visible text runs.
    function inter(a, b) { var x = Math.max(0, Math.min(a.right, b.right) - Math.max(a.left, b.left)), y = Math.max(0, Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top)); return { area: x * y, cx: (Math.max(a.left, b.left) + Math.min(a.right, b.right)) / 2, cy: (Math.max(a.top, b.top) + Math.min(a.bottom, b.bottom)) / 2 }; }
    function opaque(e) { var bg = getComputedStyle(e).backgroundColor; var m = bg.match(/rgba?\(([^)]+)\)/); if (!m) return false; var p = m[1].split(','); return p.length < 4 || parseFloat(p[3]) > 0.9; }
    for (var i = 0; i < items.length; i++) for (var j = i + 1; j < items.length; j++) {
      var A = items[i], B = items[j];
      if (A.el === B.el || A.el.contains(B.el) || B.el.contains(A.el)) continue;
      for (var ri = 0; ri < A.rects.length; ri++) for (var rj = 0; rj < B.rects.length; rj++) {
        var ra = A.rects[ri], rb = B.rects[rj], I = inter(ra, rb);
        var small = Math.min(ra.width * ra.height, rb.width * rb.height);
        if (I.area < 12 || I.area < small * 0.12) continue;
        // If something opaque sits between the top text and the other, it's an overlay, not a collision.
        var top = document.elementFromPoint(I.cx, I.cy), occluded = false;
        if (top) {
          var other = (A.el.contains(top) || top === A.el) ? B.el : A.el;
          for (var e = top; e && !e.contains(other); e = e.parentElement) if (opaque(e)) { occluded = true; break; }
        }
        if (!occluded) { out.overlap.push(A.t + '  <>  ' + B.t); ri = 1e9; break; }
      }
    }
    var pre = document.createElement('pre'); pre.id = '__layout'; pre.textContent = JSON.stringify(out); document.body.appendChild(pre);
  }
  window.addEventListener('load', function () { (document.fonts ? document.fonts.ready : Promise.resolve()).then(function () { setTimeout(run, 2500); }); });
})();
