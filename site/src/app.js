{
  const $ = (id) => document.getElementById(id);
  const data = JSON.parse($('data').textContent);
  const { apps, text } = data;
  const calm = matchMedia('(prefers-reduced-motion: reduce)');
  const touch = matchMedia('(pointer: coarse)').matches;

  // The system of the visitor changes the main button and the download tab.
  const agent = navigator.userAgent;
  const mobile = /Android|iPhone|iPad|iPod/i.test(agent) || (/Mac/.test(agent) && navigator.maxTouchPoints > 1);
  const system = /Windows/.test(agent) ? 'windows' : /Mac/.test(agent) ? 'macos' : /Linux|X11/.test(agent) ? 'linux' : 'windows';
  document.documentElement.classList.toggle('phone-visitor', mobile);
  if (!mobile) $('hero-download').querySelector('span').textContent = data.hero.downloadFor.replace('{system}', data.systems[system]);

  const tabs = document.querySelector('.tabs');
  const pick = (id) => {
    for (const list of document.querySelectorAll('.system')) list.hidden = list.dataset.system !== id;
    for (const tab of tabs.children) tab.setAttribute('aria-pressed', String(tab.dataset.pick === id));
  };
  tabs.hidden = false;
  tabs.addEventListener('click', (event) => { const tab = event.target.closest('[data-pick]'); if (tab) pick(tab.dataset.pick); });
  pick(mobile ? 'windows' : system);

  $('send').addEventListener('click', async () => {
    const url = data.url || location.href.split('#')[0];
    const note = $('send-note');
    if (navigator.share) {
      try { await navigator.share({ title: document.title, url }); return; } catch (error) { if (error.name === 'AbortError') return; }
    }
    try { await navigator.clipboard.writeText(url); note.textContent = data.hero.copied; } catch { note.textContent = data.hero.copyFailed.replace('{url}', url); }
  });

  // The demo: one screen of four columns. Each item is a loose app or a folder.
  const folderOf = new Map(apps.folders.flatMap((list, folder) => list.map((id, place) => [id, { folder: `folder-${folder}`, place }])));
  const messy = apps.start;
  const tidy = [...apps.loose, ...apps.folders.map((_, i) => `folder-${i}`)];
  const nameOf = (id) => (id.startsWith('folder-') ? text.folders[Number(id.slice(7))] : apps.names[id]);

  const build = (host, live) => {
    const nodes = new Map();
    const add = (id, folder) => {
      const node = document.createElement(live ? 'button' : 'div');
      node.className = folder ? 'item folder' : 'item';
      if (live) node.type = 'button';
      node.dataset.id = id;
      const face = document.createElement(folder ? 'b' : 'img');
      if (!folder) { face.src = `${data.icons}${id}.webp`; face.alt = ''; face.draggable = false; }
      const label = document.createElement('span');
      label.textContent = nameOf(id);
      node.append(face, label);
      host.append(node);
      nodes.set(id, node);
    };
    apps.folders.forEach((_, i) => add(`folder-${i}`, true));
    messy.forEach((id) => add(id, false));
    return (order) => {
      for (const [id, node] of nodes) {
        const inside = !order.includes(id) && folderOf.get(id);
        const slot = order.indexOf(inside ? inside.folder : id);
        node.classList.toggle('inside', Boolean(inside));
        node.classList.toggle('away', slot < 0);
        if (live) node.tabIndex = inside || slot < 0 ? -1 : 0;
        const at = slot < 0 ? 8 + Number(id.slice(7)) : slot;
        node.style.setProperty('--c', at % 4);
        node.style.setProperty('--r', Math.floor(at / 4));
        node.style.setProperty('--p', inside ? inside.place : 0);
      }
    };
  };

  const plan = $('plan');
  const showPlan = build(plan, true);
  const showPhone = build($('iphone'), false);
  let order = [...messy];
  let onPhone = [...messy];
  let writing = false;
  const same = () => order.join() === onPhone.join();
  const isTidy = () => order.some((id) => id.startsWith('folder-'));
  const say = (message) => { $('hint').textContent = message; };
  const render = () => {
    showPlan(order);
    showPhone(onPhone);
    $('write').disabled = writing || same();
    $('organize').disabled = writing;
    $('organize').querySelector('span').textContent = isTidy() ? text.undo : text.organize;
  };
  say(touch ? text.hintTouch : text.hint);
  render();
  requestAnimationFrame(() => requestAnimationFrame(() => document.documentElement.classList.add('ready')));

  let beforeTidy = null;
  $('organize').addEventListener('click', () => {
    if (isTidy()) order = beforeTidy ?? [...messy];
    else { beforeTidy = order; order = [...tidy]; }
    render();
    say(same() ? (touch ? text.hintTouch : text.hint) : text.planned);
  });

  const place = (id, slot) => {
    const next = order.filter((other) => other !== id);
    next.splice(Math.max(0, Math.min(slot, next.length)), 0, id);
    if (next.join() === order.join()) return false;
    order = next;
    render();
    return true;
  };

  // The mouse drags at once. A finger has to hold first, so that the page still scrolls.
  let drag = null;
  const slotAt = (event) => {
    const box = plan.getBoundingClientRect();
    const column = Math.floor(((event.clientX - box.left) / box.width) * 4);
    const row = Math.floor(((event.clientY - box.top) / box.height) * 5);
    return Math.max(0, Math.min(3, column)) + Math.max(0, Math.min(4, row)) * 4;
  };
  const follow = (event) => {
    drag.node.style.setProperty('--dx', `${event.clientX - drag.x}px`);
    drag.node.style.setProperty('--dy', `${event.clientY - drag.y}px`);
  };
  const lift = () => { drag.on = true; drag.node.classList.add('dragging'); };
  const drop = () => {
    if (!drag) return;
    clearTimeout(drag.timer);
    const { node, on } = drag;
    node.classList.remove('dragging');
    node.style.removeProperty('--dx');
    node.style.removeProperty('--dy');
    drag = null;
    if (on) say(same() ? (touch ? text.hintTouch : text.hint) : text.planned);
  };
  plan.addEventListener('pointerdown', (event) => {
    const node = event.target.closest('.item:not(.inside):not(.away)');
    if (!node || writing || event.button) return;
    drag = { node, id: node.dataset.id, x: event.clientX, y: event.clientY, on: false, slot: order.indexOf(node.dataset.id) };
    if (event.pointerType === 'mouse') node.setPointerCapture(event.pointerId);
    else drag.timer = setTimeout(() => { lift(); node.setPointerCapture(event.pointerId); }, 220);
  });
  plan.addEventListener('pointermove', (event) => {
    if (!drag) return;
    const far = Math.hypot(event.clientX - drag.x, event.clientY - drag.y) > 6;
    if (!drag.on) {
      if (!far) return;
      if (event.pointerType !== 'mouse') { drop(); return; }
      lift();
    }
    follow(event);
    const slot = Math.min(slotAt(event), order.length - 1);
    const from = order.indexOf(drag.id);
    if (slot !== from) {
      const box = plan.getBoundingClientRect();
      if (place(drag.id, slot)) {
        drag.x += ((slot % 4) - (from % 4)) * (box.width / 4);
        drag.y += (Math.floor(slot / 4) - Math.floor(from / 4)) * drag.node.offsetHeight;
        follow(event);
      }
    }
  });
  plan.addEventListener('pointerup', drop);
  plan.addEventListener('pointercancel', drop);
  plan.addEventListener('touchmove', (event) => { if (drag?.on) event.preventDefault(); }, { passive: false });
  plan.addEventListener('contextmenu', (event) => event.preventDefault());
  plan.addEventListener('keydown', (event) => {
    const by = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -4, ArrowDown: 4 }[event.key];
    const id = event.target.dataset?.id;
    if (!by || !id || writing) return;
    event.preventDefault();
    const slot = order.indexOf(id) + by;
    if (slot < 0 || slot >= order.length) return;
    place(id, slot);
    say(text.moved.replace('{name}', nameOf(id)).replace('{position}', slot + 1).replace('{total}', order.length));
  });

  // The apps go through the cable, and only then the iPhone changes.
  const cable = $('cable');
  const travellers = $('travellers');
  $('write').addEventListener('click', () => {
    if (writing || same()) return;
    writing = true;
    render();
    say(text.writing);
    const finish = () => {
      travellers.replaceChildren();
      onPhone = [...order];
      writing = false;
      render();
      say(text.done);
    };
    if (calm.matches) { finish(); return; }
    const total = cable.getTotalLength();
    const riders = apps.loose.map((id) => {
      const image = document.createElementNS('http://www.w3.org/2000/svg', 'image');
      image.setAttribute('href', `${data.icons}${id}.webp`);
      image.setAttribute('width', 34);
      image.setAttribute('height', 34);
      travellers.append(image);
      return image;
    });
    const start = performance.now();
    const tick = (now) => {
      const time = (now - start) / 1500;
      riders.forEach((image, i) => {
        const at = Math.max(0, Math.min(1, time * 1.75 - i * 0.107));
        const eased = at * at * (3 - 2 * at);
        const point = cable.getPointAtLength(total * eased);
        image.setAttribute('x', point.x - 17);
        image.setAttribute('y', point.y - 17);
        image.style.opacity = at <= 0 || at >= 1 ? 0 : 1;
      });
      if (time < 1) requestAnimationFrame(tick); else finish();
    };
    requestAnimationFrame(tick);
  });
}
