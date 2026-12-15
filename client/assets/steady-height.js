// A dialog marked data-dxf-steady keeps its height while it is open: it slides taller when its
// content needs room (a fold opening) and never shrinks, so nothing under the pointer jumps.
// Changing the attribute's value (another view) refits it, sliding either way.
(() => {
  if (window.__dxfSteadyHeight) return;
  window.__dxfSteadyHeight = true;
  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  const SLIDE = 'height .18s cubic-bezier(.2, 0, 0, 1)';

  const steady = el => {
    if (el.__dxfSteady) return;
    el.__dxfSteady = true;
    let held = 0;
    let key = el.getAttribute('data-dxf-steady');
    let queued = false;
    let sliding = 0;

    // offsetHeight, not the client rect: the opening animation draws a dialog scaled down.
    const natural = () => {
      el.style.transition = 'none';
      el.style.height = 'auto';
      const h = el.offsetHeight;
      el.style.height = held ? held + 'px' : '';
      void el.offsetHeight;
      return h;
    };
    const slide = (from, to) => {
      held = to;
      if (!from || reduce.matches) {
        el.style.height = to + 'px';
        return;
      }
      el.style.height = from + 'px';
      void el.offsetHeight;
      el.style.transition = SLIDE;
      el.style.height = to + 'px';
      clearTimeout(sliding);
      sliding = setTimeout(() => { sliding = 0; queue(); }, 220);
    };
    const settle = () => {
      queued = false;
      if (!el.isConnected) return stop();
      // Measuring mid-slide would cut it short; the slide's end looks again.
      if (sliding) return;
      const now = el.getAttribute('data-dxf-steady');
      const from = el.offsetHeight;
      const want = natural();
      if (now !== key) {
        key = now;
        if (Math.abs(want - from) > 0.5) return slide(from, want);
        held = want;
      } else if (want > held + 0.5) {
        return slide(held || 0, want);
      }
      if (held) el.style.height = held + 'px';
    };
    function queue() {
      if (queued) return;
      queued = true;
      requestAnimationFrame(settle);
    }
    const ours = r => r.target === el && r.attributeName === 'style' && (!held || el.style.height === held + 'px');
    const watch = new MutationObserver(records => { if (!records.every(ours)) queue(); });
    function stop() {
      watch.disconnect();
      removeEventListener('resize', queue);
      clearTimeout(sliding);
    }
    watch.observe(el, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ['open', 'class', 'hidden', 'style', 'data-dxf-steady'] });
    el.addEventListener('toggle', queue, true);
    el.addEventListener('load', queue, true);
    addEventListener('resize', queue);
    settle();
  };

  const scan = node => {
    if (node.nodeType !== 1) return;
    if (node.matches('[data-dxf-steady]')) steady(node);
    node.querySelectorAll('[data-dxf-steady]').forEach(steady);
  };
  const start = () => {
    new MutationObserver(records => records.forEach(r => r.addedNodes.forEach(scan)))
      .observe(document.body, { childList: true, subtree: true });
    scan(document.body);
  };
  if (document.body) start();
  else addEventListener('DOMContentLoaded', start, { once: true });
})();
