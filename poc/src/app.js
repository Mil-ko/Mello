(() => {
  const body = document.body;
  const navItems = Array.from(document.querySelectorAll('.nav-item'));
  const tabViews = Array.from(document.querySelectorAll('.tab-view'));
  const idleRing = document.getElementById('idle-ring');
  const glancePill = document.getElementById('glance-pill');
  const panel = document.getElementById('panel');

  let currentState = body.dataset.state || 'idle'; // idle | glance | panel
  let currentTab = body.dataset.tab || 'tasks';
  let pinned = false;
  let glanceTimer = null;
  let dwellTimer = null;
  let hideTimer = null;

  const invoke = window.__TAURI__?.core?.invoke;

  function uiLog(message) {
    if (invoke) invoke('ui_log', { message: String(message) }).catch(() => {});
  }

  function emitState(next) {
    if (!invoke) return;
    invoke('set_ui_state', { state: next }).catch((err) => {
      console.error('set_ui_state failed', next, err);
      uiLog(`set_ui_state(${next}) failed: ${err}`);
    });
  }

  function clearTimers() {
    if (glanceTimer) { clearTimeout(glanceTimer); glanceTimer = null; }
    if (dwellTimer) { clearTimeout(dwellTimer); dwellTimer = null; }
    if (hideTimer) { clearTimeout(hideTimer); hideTimer = null; }
  }

  function setTab(tab) {
    currentTab = tab;
    body.dataset.tab = tab;
    navItems.forEach((btn) => {
      const active = btn.dataset.tab === tab;
      btn.classList.toggle('active', active);
      btn.setAttribute('aria-current', active ? 'page' : 'false');
    });
    tabViews.forEach((view) => {
      const active = view.dataset.tabView === tab;
      view.hidden = !active;
    });
  }

  function setState(next, opts = {}) {
    const { force = false } = opts;
    if (!force && currentState === next) return;
    clearTimers();
    currentState = next;
    body.dataset.state = next;
    if (next !== 'panel') pinned = false;
    uiLog(`state -> ${next}`);
    emitState(next);
  }

  function showGlance() {
    if (currentState === 'panel') return;
    setState('glance');
    // Auto-promote to panel after dwell, matching "Dwell or click"
    dwellTimer = setTimeout(() => {
      if (currentState === 'glance') setState('panel');
    }, 700);
  }

  function showPanel(pin = false) {
    pinned = pin;
    setState('panel', { force: true });
  }

  function showIdle() {
    if (pinned) return;
    setState('idle');
  }

  // TEMP diagnostics: are pointer events reaching the webview at all?
  let pointerLogs = 0;
  document.addEventListener('mousemove', (e) => {
    if (pointerLogs++ < 5) uiLog(`mousemove ${e.clientX},${e.clientY}`);
  }, true);
  document.addEventListener('pointerenter', (e) => {
    uiLog(`pointerenter ${e.target && e.target.id}`);
  }, true);

  // Tab navigation
  navItems.forEach((btn) => {
    btn.addEventListener('click', () => {
      setTab(btn.dataset.tab);
    });
  });

  // Idle ring interactions
  idleRing.addEventListener('mouseenter', () => {
    uiLog('ring mouseenter');
    glanceTimer = setTimeout(showGlance, 180);
  });
  idleRing.addEventListener('mouseleave', () => {
    uiLog('ring mouseleave');
    if (glanceTimer) { clearTimeout(glanceTimer); glanceTimer = null; }
  });
  idleRing.addEventListener('click', () => showPanel(true));

  // Glance pill interactions
  glancePill.addEventListener('mouseenter', () => {
    if (hideTimer) { clearTimeout(hideTimer); hideTimer = null; }
  });
  glancePill.addEventListener('mouseleave', () => {
    uiLog('glance mouseleave');
    if (currentState === 'glance') {
      hideTimer = setTimeout(showIdle, 250);
    }
  });
  glancePill.addEventListener('click', () => showPanel(true));

  // Panel interactions - a click pins it open; leaving unpinned hides it
  panel.addEventListener('click', () => {
    pinned = true;
  });
  panel.addEventListener('mouseleave', () => {
    uiLog(`panel mouseleave (pinned=${pinned})`);
    if (currentState === 'panel' && !pinned) {
      hideTimer = setTimeout(showIdle, 350);
    }
  });
  panel.addEventListener('mouseenter', () => {
    if (hideTimer) { clearTimeout(hideTimer); hideTimer = null; }
  });

  // Click on panel background chrome pins/open behavior is natural; 
  // clicking outside content is handled by window blur/hide from Rust.
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      if (currentState === 'panel') {
        pinned = false;
        setState('idle');
      } else if (currentState === 'glance') {
        setState('idle');
      }
    }
  });

  // Listen for state commands from Rust/Tauri
  if (window.__TAURI__?.event?.listen) {
    window.__TAURI__.event.listen('ui-state', (event) => {
      const next = event.payload?.state;
      if (next === 'idle' || next === 'glance' || next === 'panel') {
        if (next === 'panel') pinned = !!event.payload?.pinned;
        setState(next, { force: true });
      }
    });
  }

  // Expose for debugging / Rust eval if needed
  window.melloSetState = (s, pin = false) => { pinned = !!pin; setState(s, { force: true }); };
  window.melloSetTab = setTab;

  // Reveal the UI only once Rust has applied the first window geometry, so the
  // window never flashes at the compositor's provisional size.
  function reveal() {
    if (body.dataset.ready === '1') return;
    body.dataset.ready = '1';
    uiLog('ui revealed');
  }

  setTab(currentTab);
  if (invoke) {
    invoke('ui_ready')
      .then(reveal)
      .catch((err) => {
        console.warn('ui_ready failed; revealing anyway', err);
        reveal();
      });
  } else {
    setTimeout(reveal, 0);
  }
})();
