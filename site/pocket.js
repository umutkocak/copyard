// Pockets have the shape of the one in the logo. They are sewn while they come into view, stitch by stitch,
// from the middle of the top down both sides to the tip.
(() => {
  const calm = matchMedia('(prefers-reduced-motion: reduce)');
  const SVG = 'http://www.w3.org/2000/svg';
  const STITCH = 17, NEXT = 30;

  /// The right half of the outline, as corners with how round they are.
  function half(w, h, inset) {
    const foot = Math.min(230, w * .2), slant = Math.min(46, w * .037);
    const low = h - foot - inset * .4, side = w - inset - slant * low / h;
    const large = w > 700 ? 34 : 20;
    return [[w / 2, inset, 0], [w - inset, inset, inset ? 5 : 0], [side, low, large], [w / 2, h - inset * 1.1, large * 1.7]];
  }
  /// A line through the corners. The last one is the tip, and the line ends in the middle of its curve.
  function line(corners, whole) {
    const [w2] = corners[0];
    const mirrored = whole ? corners.slice(1, -1).reverse().map(([x, y, r]) => [2 * w2 - x, y, r]) : [];
    const places = [...corners, ...mirrored];
    const tip = corners[corners.length - 1], before = corners[corners.length - 2];
    const beyond = [2 * w2 - before[0], before[1]];
    let path = '';
    places.forEach(([x, y, r], index) => {
      const last = places[index - 1] || places[places.length - 1];
      const next = places[index + 1] || (whole ? places[0] : beyond);
      const toward = ([a, b]) => {
        const length = Math.hypot(a - x, b - y) || 1;
        return [x + (a - x) * r / length, y + (b - y) * r / length];
      };
      const [from, to] = [toward(last), toward(next)];
      if (!index) path += `M${x} ${y}`;
      else if (!whole && y === tip[1]) path += `L${from} Q${(from[0] + x) / 2} ${(from[1] + y) / 2} ${x} ${(from[1] + y) / 2}`;
      else path += `L${from} Q${x} ${y} ${to}`;
    });
    return whole ? `${path}Z` : path;
  }

  const pockets = [...document.querySelectorAll('[data-pocket]')].map(pocket => {
    const seams = document.createElementNS(SVG, 'svg');
    seams.classList.add('seams');
    seams.setAttribute('aria-hidden', 'true');
    pocket.prepend(seams);
    return { pocket, seams, stitches: [], sewn: 0 };
  });
  function shape(entry) {
    const { pocket, seams } = entry;
    const { offsetWidth: w, offsetHeight: h } = pocket;
    pocket.style.setProperty('--shape', `path("${line(half(w, h, 0), true)}")`);
    const thread = document.createElementNS(SVG, 'path');
    thread.setAttribute('d', line(half(w, h, w > 700 ? 26 : 13), false));
    const length = thread.getTotalLength();
    const done = entry.sewn / entry.stitches.length || 0;
    entry.stitches = [];
    seams.textContent = '';
    const steps = Math.floor(length / NEXT), gap = length / steps;
    for (let step = 0; step < steps; step += 1) {
      const from = thread.getPointAtLength((step + .5) * gap - STITCH / 2);
      const to = thread.getPointAtLength((step + .5) * gap + STITCH / 2);
      const pair = document.createElementNS(SVG, 'path');
      pair.setAttribute('d', `M${from.x} ${from.y}L${to.x} ${to.y}M${w - from.x} ${from.y}L${w - to.x} ${to.y}`);
      seams.append(pair);
      // The run along the top is as if it hung down a little, so that it is sewn as well.
      entry.stitches.push({ pair, y: Math.max(to.y, 0) + Math.min(step * gap, w / 2) * .12 });
    }
    // What was sewn stays sewn when the pocket changes its size.
    entry.sewn = Math.round(done * steps);
    for (const { pair } of entry.stitches.slice(0, entry.sewn)) pair.classList.add('sewn');
    sew();
  }
  function sew() {
    for (const entry of pockets) {
      const reach = innerHeight * .86 - entry.pocket.getBoundingClientRect().top;
      while (entry.sewn < entry.stitches.length && (calm.matches || entry.stitches[entry.sewn].y < reach)) {
        entry.stitches[entry.sewn].pair.classList.add('sewn');
        entry.sewn += 1;
      }
    }
  }
  const resized = new ResizeObserver(changes => {
    for (const { target } of changes) shape(pockets.find(({ pocket }) => pocket === target));
  });
  for (const { pocket } of pockets) resized.observe(pocket);
  addEventListener('scroll', sew, { passive: true });
})();
