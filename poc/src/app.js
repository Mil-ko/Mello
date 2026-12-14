// Mello Floating Control Center — Plain JavaScript frontend.
// Single window, single active module mounted at a time from <template>.
// Native Linux stats, audio, media, clipboard, and window geometry are owned by Rust.

(() => {
  'use strict';

  const RING_RADIUS = 54;
  const RING_LENGTH = 2 * Math.PI * RING_RADIUS;
  const MODES = { focus: 25 * 60, short: 5 * 60, long: 15 * 60 };
  const NEXT_MODE = { focus: 'short', short: 'focus', long: 'focus' };
  const STORAGE_KEY = 'mello.control.v2';
  const DAY_LETTERS = ['S', 'M', 'T', 'W', 'T', 'F', 'S'];
  const DAY_SHORT = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
  const DAY_NAMES = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
  const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

  const MODULES = {
    home: {
      title: 'Home',
      icon: '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M11.47 3.84a.75.75 0 011.06 0l8.69 8.69a.75.75 0 101.06-1.06l-8.689-8.69a2.25 2.25 0 00-3.182 0l-8.69 8.69a.75.75 0 001.061 1.06l8.69-8.69z"/><path d="M12 5.432l8.159 8.159c.03.03.06.058.091.086v6.198c0 1.035-.84 1.875-1.875 1.875H15a.75.75 0 01-.75-.75v-4.5a.75.75 0 00-.75-.75h-3a.75.75 0 00-.75.75V21a.75.75 0 01-.75.75H5.625a1.875 1.875 0 01-1.875-1.875v-6.198a2.29 2.29 0 00.091-.086L12 5.43z"/></svg>',
    },
    music: {
      title: 'Music',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M9 18V5l10-2v13"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/></svg>',
    },
    clipboard: {
      title: 'Clipboard',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 7a2 2 0 012-2h4l2 2h8a2 2 0 012 2v8a2 2 0 01-2 2H5a2 2 0 01-2-2V7z"/></svg>',
    },
    volume: {
      title: 'Volume',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/><path d="M4 12h16"/></svg>',
    },
    calculator: {
      title: 'Calculator',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="5" y="3" width="14" height="18" rx="2.5"/><path d="M8.5 7h7"/></svg>',
    },
    revenue: {
      title: 'Revenue',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 19h16"/><path d="M5 15l4.5-4.5 3.5 3L19 7"/></svg>',
    },
    focus: {
      title: 'Focus',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="13" r="7"/><path d="M12 10v3l2 2M9 3h6"/></svg>',
    },
    tasks: {
      title: 'Tasks',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="4" y="4" width="16" height="16" rx="3"/><path d="M8.5 12.2l2.3 2.3 4.7-4.8"/></svg>',
    },
    notes: {
      title: 'Notes',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M14 3H7a2 2 0 00-2 2v14a2 2 0 002 2h10a2 2 0 002-2V8z"/><path d="M14 3v5h5"/></svg>',
    },
    calendar: {
      title: 'Calendar',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="5" width="18" height="16" rx="2"/><path d="M16 3v4M8 3v4M3 10h18"/></svg>',
    },
    speed: {
      title: 'Speed Test',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 13l4-4"/><path d="M5.6 18.4A9 9 0 1118.4 18.4"/><circle cx="12" cy="13" r="1.5" fill="currentColor"/></svg>',
    },
    frequent: {
      title: 'Frequent Apps',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l2.4 4.8 5.3.8-3.8 3.7.9 5.3L12 15.1l-4.8 2.5.9-5.3-3.8-3.7 5.3-.8L12 3z"/></svg>',
    },
    roulette: {
      title: 'Roulette',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 3v9l6.4 6.4"/><path d="M12 12L5.6 18.4"/><circle cx="12" cy="12" r="2" fill="currentColor"/></svg>',
    },
    settings: {
      title: 'Settings',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 00.33 1.82l.06.06a2 2 0 11-2.83 2.83l-.06-.06a1.65 1.65 0 00-1.82-.33 1.65 1.65 0 00-1 1.51V21a2 2 0 11-4 0v-.09A1.65 1.65 0 009 19.4a1.65 1.65 0 00-1.82.33l-.06.06a2 2 0 11-2.83-2.83l.06-.06a1.65 1.65 0 00.33-1.82 1.65 1.65 0 00-1.51-1H3a2 2 0 110-4h.09A1.65 1.65 0 004.6 9a1.65 1.65 0 00-.33-1.82l-.06-.06a2 2 0 112.83-2.83l.06.06a1.65 1.65 0 001.82.33H9a1.65 1.65 0 001-1.51V3a2 2 0 114 0v.09a1.65 1.65 0 001 1.51 1.65 1.65 0 001.82-.33l.06-.06a2 2 0 112.83 2.83l-.06.06a1.65 1.65 0 00-.33 1.82V9c.26.6.79 1 1.51 1H21a2 2 0 110 4h-.09a1.65 1.65 0 00-1.51 1z"/></svg>',
    },
    apps: {
      title: 'Apps',
      icon: '<svg viewBox="0 0 16 16" fill="currentColor"><rect x="2" y="2" width="5" height="5" rx="1.2"/><rect x="9" y="2" width="5" height="5" rx="1.2"/><rect x="2" y="9" width="5" height="5" rx="1.2"/><rect x="9" y="9" width="5" height="5" rx="1.2"/></svg>',
    },
    search: {
      title: 'Search',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/></svg>',
    },
  };

  const TODAY_EVENTS = [
    { time: '09:30', title: 'Standup', sub: '30 min' },
    {
      time: '10:30',
      title: 'Design review',
      sub: 'Meet · active',
      active: true,
      join: 'https://meet.jit.si/mello-design-review',
    },
    { time: '13:00', title: 'Focus block', sub: 'Deep work' },
    { time: '16:00', title: '1:1 with Sara', sub: '45 min' },
  ];

  const tauriCore = window.__TAURI__?.core;
  const tauriEvent = window.__TAURI__?.event;
  const invoke = tauriCore ? tauriCore.invoke.bind(tauriCore) : null;

  const host = document.getElementById('tab-host');
  const dockEl = document.getElementById('dock');
  const dockItems = Array.from(document.querySelectorAll('.dock-item'));
  const pillEl = document.getElementById('pill');
  const pillTextEl = document.getElementById('pill-text');
  const topTitleEl = document.getElementById('topbar-active-title');
  const topIconEl = document.getElementById('topbar-active-icon');
  const batteryPillEl = document.getElementById('battery-pill');
  const batteryPctEl = document.getElementById('battery-pct');
  const batteryFillEl = document.getElementById('battery-fill');
  const quickVolBtn = document.getElementById('btn-quick-vol');
  const toastEl = document.getElementById('toast');

  let backendSettings = {
    panel: { width: 500, height: 240 },
    edge_offset: { x: 0, y: 8 },
    adaptive_size: true,
    auto_collapse: true,
    weather_city: 'Bole, ET',
    use_24h: true,
    revenue_source: null,
    theme: 'obsidian',
    accent_color: null,
  };

  const THEME_ACCENTS = {
    obsidian: '#0a84ff',
    midnight: '#38bdf8',
    emerald: '#34d399',
    amber: '#f59e0b',
    rose: '#f472b6',
    favourite :'#423d40'
  };

  function hexToRgba(hex, alpha) {
    const clean = (hex || '').replace('#', '');
    if (clean.length !== 6) return '';
    const r = parseInt(clean.slice(0, 2), 16);
    const g = parseInt(clean.slice(2, 4), 16);
    const b = parseInt(clean.slice(4, 6), 16);
    if (Number.isNaN(r) || Number.isNaN(g) || Number.isNaN(b)) return '';
    return `rgba(${r}, ${g}, ${b}, ${alpha})`;
  }

  function applyTheme(theme, accentColor) {
    const validTheme = THEME_ACCENTS[theme] ? theme : 'obsidian';
    document.documentElement.dataset.theme = validTheme;
    const rootStyle = document.documentElement.style;
    if (accentColor && /^#[0-9a-fA-F]{6}$/.test(accentColor)) {
      rootStyle.setProperty('--blue', accentColor);
      rootStyle.setProperty('--blue-glow', hexToRgba(accentColor, 0.36));
    } else {
      rootStyle.removeProperty('--blue');
      rootStyle.removeProperty('--blue-glow');
    }
  }

  let lastMedia = { active: false, status: 'Stopped', title: '', artist: '', player: 'No player' };
  let lastSys = null;
  let lastAudio = null;
  let calendarEvents = [];
  let selectedDate = isoOf(new Date());
  let calcExpr = '';
  let calcResult = '0';
  let calcTape = [];
  let revConfigOpen = false;
  let clipQuery = '';
  let notesQuery = '';
  let searchQuery = '';
  let freqQuery = '';
  let speedRunning = false;
  let rouletteSpinning = false;
  let rouletteAngle = 0;
  let collapseHoldUntil = 0;

  // ---------- persisted frontend state ----------

  function defaultState() {
    return {
      tab: 'home',
      ui: 'collapsed',
      timer: {
        mode: 'focus',
        remaining: 18 * 60 + 42,
        running: false,
        endAt: null,
        lastTick: null,
        session: 3,
        sessions: 4,
        focusedSeconds: 125 * 60,
      },
      focusTaskId: 'task-report',
      tasks: [
        { id: 'task-report', title: 'Finish report', tag: '#work', done: false },
        { id: 'task-sara', title: 'Reply to Sara', tag: '#chat', done: false },
        { id: 'task-pr', title: 'Review PR #214', tag: '#code', done: true },
      ],
      notes: [
        {
          id: 'note-launch',
          title: 'Launch checklist',
          desc: 'Confirm pricing copy and record demo before Friday.',
          tag: '#work',
        },
        {
          id: 'note-ideas',
          title: 'Control center ideas',
          desc: 'Top-center pill expands into compact modules.',
          tag: '#ideas',
        },
      ],
      speedHistory: [],
      roulettePrompt: '',
      rouletteOptions: ['Deep Work', 'Quick Break', 'Clear Inbox'],
      clipboard: [
        { id: 'clip-1', title: 'hello@mello.app', meta: 'Pinned', text: 'hello@mello.app', pinned: true },
        { id: 'clip-2', title: 'npm run build', meta: 'Terminal', text: 'npm run build', pinned: false },
      ],
      weatherCache: {
        city: 'Bole, ET',
        temp: 24,
        cond: 'Partly cloudy',
        fetchedAt: 0,
      },
    };
  }

  function loadState() {
    const base = defaultState();
    try {
      const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) || 'null');
      if (saved && typeof saved === 'object') {
        const merged = Object.assign({}, base, saved);
        merged.timer = Object.assign({}, base.timer, saved.timer || {});
        merged.weatherCache = Object.assign({}, base.weatherCache, saved.weatherCache || {});
        if (!Array.isArray(merged.tasks)) merged.tasks = base.tasks;
        if (!Array.isArray(merged.notes)) merged.notes = base.notes;
        if (!Array.isArray(merged.clipboard)) merged.clipboard = base.clipboard;
        if (!Array.isArray(merged.speedHistory)) merged.speedHistory = [];
        if (!Array.isArray(merged.rouletteOptions)) merged.rouletteOptions = base.rouletteOptions;
        if (typeof merged.roulettePrompt !== 'string') merged.roulettePrompt = '';
        if (!MODULES[merged.tab]) merged.tab = 'home';
        merged.ui = 'collapsed';
        return merged;
      }
    } catch (_) {}
    return base;
  }

  const state = loadState();

  function save() {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(state));
    } catch (_) {}
  }

  function isoOf(d) {
    return (
      d.getFullYear() +
      '-' +
      String(d.getMonth() + 1).padStart(2, '0') +
      '-' +
      String(d.getDate()).padStart(2, '0')
    );
  }

  function clockStr(seconds) {
    const s = Math.max(0, Math.round(seconds));
    return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0');
  }

  function formatTimeNow(date, use24h) {
    let h = date.getHours();
    const m = String(date.getMinutes()).padStart(2, '0');
    if (use24h) return String(h).padStart(2, '0') + ':' + m;
    const ampm = h >= 12 ? 'PM' : 'AM';
    h = h % 12 || 12;
    return h + ':' + m + ' ' + ampm;
  }

  function formatDateShort(date) {
    return DAY_SHORT[date.getDay()] + ', ' + MONTHS[date.getMonth()] + ' ' + date.getDate();
  }

  function showToast(msg) {
    if (!toastEl) return;
    toastEl.textContent = msg;
    toastEl.classList.add('visible');
    clearTimeout(showToast.timer);
    showToast.timer = setTimeout(() => toastEl.classList.remove('visible'), 1900);
  }

  async function copyToClipboard(text) {
    if (invoke) {
      try {
        await invoke('write_system_clipboard', { text });
        return true;
      } catch (_) {}
    }
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch (_) {
      return false;
    }
  }

  // ---------- pill & topbar status ----------

  function updatePill() {
    if (!pillTextEl) return;
    document.body.dataset.media = lastMedia.active && lastMedia.status === 'Playing' ? 'playing' : 'idle';
    if (state.timer.running) {
      pillTextEl.textContent = 'Mello · ' + clockStr(state.timer.remaining);
      pillEl.title = 'Mello · Focusing';
      return;
    }
    pillTextEl.textContent = 'Mello';
    pillEl.title = 'Mello · ' + formatTimeNow(new Date(), backendSettings.use_24h);
  }

  function updateTopBarStats() {
    if (lastSys && batteryPillEl) {
      if (lastSys.battery_present && Number.isFinite(lastSys.battery_percent)) {
        batteryPillEl.hidden = false;
        const pct = lastSys.battery_percent;
        batteryPctEl.textContent = pct + '%';
        batteryFillEl.style.width = Math.max(8, pct) + '%';
        batteryPillEl.classList.toggle('low', pct <= 20 && !lastSys.battery_charging);
        batteryPillEl.classList.toggle('charging', Boolean(lastSys.battery_charging));
        batteryPillEl.title = lastSys.battery_charging
          ? 'Battery ' + pct + '% (Charging)'
          : 'Battery ' + pct + '%';
      } else {
        batteryPillEl.hidden = true;
      }
    }
    if (lastAudio && quickVolBtn) {
      quickVolBtn.classList.toggle('muted', Boolean(lastAudio.master_muted));
      quickVolBtn.title = lastAudio.master_muted
        ? 'Output muted — open Volume'
        : 'Volume ' + lastAudio.master_volume + '%';
    }
  }

  // ---------- polling ONLY while visible ----------

  let pollHandle = null;

  async function refreshLiveData() {
    if (!invoke) return;
    try {
      const [sys, media, audio] = await Promise.all([
        invoke('get_system_stats'),
        invoke('get_media_state'),
        state.tab === 'volume' || state.ui === 'panel' ? invoke('get_audio_state') : Promise.resolve(lastAudio),
      ]);
      lastSys = sys;
      lastMedia = media;
      if (audio) lastAudio = audio;
      updatePill();
      updateTopBarStats();
      if (state.ui === 'panel') {
        if (state.tab === 'home') patchHomeStats();
        if (state.tab === 'music') patchMusicView();
      }
    } catch (_) {}
  }

  function startPolling() {
    stopPolling();
    refreshLiveData();
    pollHandle = setInterval(() => {
      if (state.ui === 'hidden' || document.hidden) return;
      if (state.tab === 'home') {
        const clk = document.getElementById('home-clock');
        const dt = document.getElementById('home-date');
        if (clk) clk.textContent = formatTimeNow(new Date(), backendSettings.use_24h);
        if (dt) dt.textContent = formatDateShort(new Date());
      }
      refreshLiveData();
    }, 2500);
  }

  function stopPolling() {
    if (pollHandle !== null) {
      clearInterval(pollHandle);
      pollHandle = null;
    }
  }

  // ---------- focus timer ----------

  let timerHandle = null;

  function restoreTimer() {
    const t = state.timer;
    if (!t.running) {
      t.endAt = null;
      t.lastTick = null;
      return;
    }
    if (!Number.isFinite(t.endAt)) t.endAt = Date.now() + t.remaining * 1000;
    t.remaining = Math.max(0, Math.ceil((t.endAt - Date.now()) / 1000));
    t.lastTick = Date.now();
    if (t.remaining === 0) finishTimer(true);
  }

  function tickTimer() {
    const t = state.timer;
    if (!t.running) {
      stopTimerTicks();
      return;
    }
    const now = Date.now();
    if (Number.isFinite(t.lastTick)) {
      const delta = Math.min(10, Math.max(0, (now - t.lastTick) / 1000));
      if (t.mode === 'focus') t.focusedSeconds += delta;
    }
    t.lastTick = now;
    t.remaining = Math.max(0, Math.ceil((t.endAt - now) / 1000));
    if (t.remaining === 0) {
      finishTimer(false);
      return;
    }
    patchTimerUI();
    updatePill();
  }

  function startTimerTicks() {
    if (timerHandle !== null) return;
    tickTimer();
    timerHandle = setInterval(tickTimer, 1000);
  }

  function stopTimerTicks() {
    if (timerHandle !== null) {
      clearInterval(timerHandle);
      timerHandle = null;
    }
  }

  function finishTimer(silent) {
    stopTimerTicks();
    const t = state.timer;
    const wasFocus = t.mode === 'focus';
    t.running = false;
    t.endAt = null;
    t.lastTick = null;
    if (wasFocus) {
      t.session = (t.session % t.sessions) + 1;
      t.mode = 'short';
      t.remaining = MODES.short;
      t.totalSeconds = MODES.short;
    } else {
      t.mode = 'focus';
      t.remaining = MODES.focus;
      t.totalSeconds = MODES.focus;
    }
    save();
    patchTimerUI();
    updatePill();
    if (!silent) showToast(wasFocus ? 'Focus complete — short break ready' : 'Break over');
  }

  function toggleTimer() {
    const t = state.timer;
    if (t.running) {
      t.remaining = Math.max(0, Math.ceil((t.endAt - Date.now()) / 1000));
      t.running = false;
      t.endAt = null;
      t.lastTick = null;
      stopTimerTicks();
    } else {
      if (t.remaining <= 0) t.remaining = t.totalSeconds || MODES[t.mode] || MODES.focus;
      t.running = true;
      t.endAt = Date.now() + t.remaining * 1000;
      t.lastTick = Date.now();
      startTimerTicks();
    }
    save();
    patchTimerUI();
    updatePill();
  }

  function patchTimerUI() {
    const t = state.timer;
    const timeCard = document.getElementById('home-time-card');
    if (timeCard) {
      const task = state.tasks.find((x) => x.id === state.focusTaskId && !x.done);
      timeCard.title = (t.running ? 'Focusing · ' : 'Focus · ') + clockStr(t.remaining) + (task ? ' · ' + task.title : '');
    }

    const timeEl = document.getElementById('timer-time');
    if (!timeEl) return;
    const dur = t.totalSeconds || MODES[t.mode] || 1;
    const frac = Math.min(1, Math.max(0, t.remaining / dur));
    timeEl.textContent = clockStr(t.remaining);
    document.querySelectorAll('.seg-btn').forEach((btn) => {
      btn.classList.toggle('active', btn.dataset.mode === t.mode);
    });
    const ring = document.getElementById('timer-ring');
    if (ring) ring.style.strokeDashoffset = String(RING_LENGTH * (1 - frac));
    const tog = document.getElementById('timer-toggle');
    if (tog) tog.textContent = t.running ? 'Pause' : 'Resume';
    const linked = document.getElementById('linked-name');
    if (linked) {
      const task = state.tasks.find((x) => x.id === state.focusTaskId && !x.done);
      linked.textContent = task ? task.title : 'No task linked';
    }
    const total = document.getElementById('stat-focused');
    if (total) {
      const mins = Math.floor(t.focusedSeconds / 60);
      const h = Math.floor(mins / 60);
      total.textContent = (h > 0 ? h + 'h ' + String(mins % 60).padStart(2, '0') + 'm' : mins + 'm') + ' today';
    }
    const dots = document.getElementById('session-dots');
    if (dots) {
      dots.replaceChildren();
      for (let i = 1; i <= t.sessions; i += 1) {
        const dot = document.createElement('span');
        dot.className = 'session-dot' + (i < t.session ? ' done' : i === t.session ? ' current' : '');
        dots.append(dot);
      }
    }
    document.querySelectorAll('.seg-btn').forEach((b) => {
      b.classList.toggle('active', b.dataset.mode === t.mode);
    });
  }

  // ---------- WEATHER ----------

  function wmoDescription(code) {
    if (code === 0) return 'Clear sky';
    if (code <= 3) return 'Partly cloudy';
    if (code <= 48) return 'Foggy';
    if (code <= 67) return 'Rain';
    if (code <= 77) return 'Snow';
    if (code <= 82) return 'Showers';
    return 'Thunderstorm';
  }

  async function fetchWeather(force) {
    const city = backendSettings.weather_city || 'Bole, ET';
    const cache = state.weatherCache;
    const age = Date.now() - (cache.fetchedAt || 0);
    if (!force && cache.city === city && age < 20 * 60 * 1000) {
      patchWeatherUI();
      return;
    }

    const queryCity = city.split(',')[0].trim();
    const ctrl = new AbortController();
    const timer = setTimeout(() => ctrl.abort(), 3500);
    try {
      const geoRes = await fetch(
        'https://geocoding-api.open-meteo.com/v1/search?name=' +
          encodeURIComponent(queryCity) +
          '&count=1&language=en&format=json',
        { signal: ctrl.signal },
      );
      const geo = await geoRes.json();
      const loc = geo?.results?.[0];
      if (!loc) throw new Error('City not found');

      const wRes = await fetch(
        'https://api.open-meteo.com/v1/forecast?latitude=' +
          loc.latitude +
          '&longitude=' +
          loc.longitude +
          '&current=temperature_2m,weather_code',
        { signal: ctrl.signal },
      );
      const w = await wRes.json();
      const temp = Math.round(w?.current?.temperature_2m ?? 24);
      const code = Number(w?.current?.weather_code ?? 2);
      state.weatherCache = {
        city,
        temp,
        cond: wmoDescription(code),
        fetchedAt: Date.now(),
      };
      save();
      patchWeatherUI();
      if (force) showToast('Weather updated for ' + city);
    } catch (_) {
      state.weatherCache.city = city;
      patchWeatherUI();
    } finally {
      clearTimeout(timer);
    }
  }

  function patchWeatherUI() {
    const tEl = document.getElementById('weather-temp');
    const cEl = document.getElementById('weather-city');
    const cardEl = document.getElementById('weather-card');
    if (tEl) tEl.textContent = state.weatherCache.temp + '°C';
    if (cEl) cEl.textContent = backendSettings.weather_city || state.weatherCache.city;
    if (cardEl) cardEl.title = state.weatherCache.cond;
  }

  // ---------- MODULE BINDINGS ----------

  function patchHomeStats() {
    const cpuEl = document.getElementById('sys-cpu');
    const cpuBar = document.getElementById('sys-cpu-bar');
    const ramEl = document.getElementById('sys-ram');
    const ramBar = document.getElementById('sys-ram-bar');
    const sysCard = document.getElementById('home-sys-card');
    if (!lastSys || !cpuEl) return;
    cpuEl.textContent = lastSys.cpu_percent + '%';
    cpuBar.style.width = Math.max(3, lastSys.cpu_percent) + '%';
    ramEl.textContent = lastSys.ram_percent + '%';
    ramBar.style.width = Math.max(3, lastSys.ram_percent) + '%';
    if (sysCard) {
      sysCard.title =
        'RAM: ' + lastSys.ram_used_gb.toFixed(1) + ' / ' + lastSys.ram_total_gb.toFixed(1) + ' GB';
    }
  }

  function bindHome(view) {
    const clk = view.querySelector('#home-clock');
    const dt = view.querySelector('#home-date');
    const now = new Date();
    clk.textContent = formatTimeNow(now, backendSettings.use_24h);
    dt.textContent = formatDateShort(now);

    view.querySelector('#home-clock-btn').addEventListener('click', async () => {
      backendSettings.use_24h = !backendSettings.use_24h;
      clk.textContent = formatTimeNow(new Date(), backendSettings.use_24h);
      if (invoke) {
        try {
          backendSettings = await invoke('update_settings', {
            patch: { use_24h: backendSettings.use_24h },
          });
        } catch (_) {}
      }
      showToast(backendSettings.use_24h ? '24-hour clock' : '12-hour clock');
    });

    view.querySelector('#weather-refresh').addEventListener('click', () => fetchWeather(true));
    patchTimerUI();
    patchHomeStats();
    patchWeatherUI();
    fetchWeather(false);
  }

  function patchMusicView() {
    const eq = document.getElementById('music-eq');
    const player = document.getElementById('music-player');
    const title = document.getElementById('music-title');
    const artist = document.getElementById('music-artist');
    const playIcon = document.getElementById('music-play-icon');
    const volSlider = document.getElementById('music-vol-slider');
    const volPct = document.getElementById('music-vol-pct');
    if (!title) return;

    if (eq) eq.classList.toggle('playing', lastMedia.status === 'Playing');
    player.textContent = lastMedia.active ? lastMedia.player : 'No player';
    title.textContent = lastMedia.title || 'Nothing playing';
    artist.textContent = lastMedia.artist || (lastMedia.active ? lastMedia.status : 'Start media in any app');
    if (playIcon) {
      playIcon.innerHTML =
        lastMedia.status === 'Playing'
          ? '<path d="M6 5h4v14H6zm8 0h4v14h-4z"/>'
          : '<path d="M8 5v14l11-7z"/>';
    }
    const vol = lastMedia.volume ?? lastAudio?.master_volume ?? 55;
    if (volSlider && document.activeElement !== volSlider) volSlider.value = String(Math.min(100, vol));
    if (volPct) volPct.textContent = Math.min(100, vol) + '%';
  }

  function bindMusic(view) {
    patchMusicView();
    const sendMedia = async (action, volume) => {
      if (!invoke) return;
      try {
        await invoke('media_control', {
          service: lastMedia.service || null,
          action,
          volume: volume ?? null,
        });
        setTimeout(refreshLiveData, 180);
      } catch (err) {
        showToast(String(err));
      }
    };
    view.querySelector('#music-prev').addEventListener('click', () => sendMedia('previous'));
    view.querySelector('#music-play').addEventListener('click', () => sendMedia('play_pause'));
    view.querySelector('#music-next').addEventListener('click', () => sendMedia('next'));
    view.querySelector('#music-refresh').addEventListener('click', () => {
      refreshLiveData();
      showToast('Refreshed media state');
    });
    const slider = view.querySelector('#music-vol-slider');
    const pct = view.querySelector('#music-vol-pct');
    slider.addEventListener('input', () => {
      pct.textContent = slider.value + '%';
    });
    slider.addEventListener('change', async () => {
      const val = Number(slider.value);
      if (lastMedia.active && lastMedia.volume !== null) {
        await sendMedia('volume', val);
      } else if (invoke) {
        await invoke('set_audio_master', { percent: val }).catch(() => {});
      }
    });
  }

  async function bindVolume(view) {
    const sinkSel = view.querySelector('#vol-sink-select');
    const masterSlider = view.querySelector('#vol-master-slider');
    const masterPct = view.querySelector('#vol-master-pct');
    const masterMute = view.querySelector('#vol-master-mute');
    const micSlider = view.querySelector('#vol-mic-slider');
    const micPct = view.querySelector('#vol-mic-pct');
    const micMute = view.querySelector('#vol-mic-mute');
    const appList = view.querySelector('#vol-app-list');

    async function loadAudio() {
      if (!invoke) {
        appList.innerHTML = '<div class="empty-msg">Audio IPC requires Tauri backend</div>';
        return;
      }
      try {
        lastAudio = await invoke('get_audio_state');
        updateTopBarStats();
        sinkSel.replaceChildren();
        if (lastAudio.sinks.length === 0) {
          const opt = document.createElement('option');
          opt.textContent = 'No audio output devices';
          sinkSel.append(opt);
        } else {
          for (const s of lastAudio.sinks) {
            const opt = document.createElement('option');
            opt.value = s.name;
            opt.textContent = s.label;
            opt.selected = s.is_default;
            sinkSel.append(opt);
          }
        }
        masterSlider.value = String(Math.min(120, lastAudio.master_volume));
        masterPct.textContent = lastAudio.master_volume + '%';
        masterMute.classList.toggle('is-muted', lastAudio.master_muted);

        micSlider.disabled = !lastAudio.mic_available;
        micSlider.value = String(Math.min(120, lastAudio.mic_volume));
        micPct.textContent = lastAudio.mic_available ? lastAudio.mic_volume + '%' : 'N/A';
        micMute.classList.toggle('is-muted', lastAudio.mic_muted);

        appList.replaceChildren();
        if (lastAudio.apps.length === 0) {
          const empty = document.createElement('div');
          empty.className = 'empty-msg';
          empty.textContent = 'No active app audio streams';
          appList.append(empty);
        } else {
          for (const app of lastAudio.apps) {
            const row = document.createElement('div');
            row.className = 'app-vol-row';
            const nameBtn = document.createElement('button');
            nameBtn.type = 'button';
            nameBtn.className = 'app-vol-name' + (app.muted ? ' is-muted' : '');
            nameBtn.textContent = app.name;
            nameBtn.title = app.muted ? 'Unmute ' + app.name : 'Mute ' + app.name;
            nameBtn.addEventListener('click', async () => {
              await invoke('set_app_mute', { index: app.index, muted: !app.muted });
              loadAudio();
            });

            const slider = document.createElement('input');
            slider.type = 'range';
            slider.className = 'range-slider';
            slider.min = '0';
            slider.max = '120';
            slider.value = String(Math.min(120, app.volume));
            const pct = document.createElement('span');
            pct.className = 'vol-pct';
            pct.textContent = app.volume + '%';
            slider.addEventListener('input', () => {
              pct.textContent = slider.value + '%';
            });
            slider.addEventListener('change', async () => {
              await invoke('set_app_volume', { index: app.index, percent: Number(slider.value) });
            });
            row.append(nameBtn, slider, pct);
            appList.append(row);
          }
        }
      } catch (err) {
        const msg = document.createElement('div');
        msg.className = 'empty-msg';
        msg.textContent = 'Audio error: ' + err;
        appList.replaceChildren(msg);
      }
    }

    sinkSel.addEventListener('change', async () => {
      if (!invoke || !sinkSel.value) return;
      await invoke('set_audio_sink', { name: sinkSel.value }).catch((e) => showToast(String(e)));
      loadAudio();
    });
    masterSlider.addEventListener('input', () => {
      masterPct.textContent = masterSlider.value + '%';
    });
    masterSlider.addEventListener('change', async () => {
      if (invoke) await invoke('set_audio_master', { percent: Number(masterSlider.value) });
    });
    masterMute.addEventListener('click', async () => {
      if (!invoke || !lastAudio) return;
      await invoke('set_audio_mute', { muted: !lastAudio.master_muted });
      loadAudio();
    });
    micSlider.addEventListener('input', () => {
      micPct.textContent = micSlider.value + '%';
    });
    micSlider.addEventListener('change', async () => {
      if (invoke) await invoke('set_mic_volume', { percent: Number(micSlider.value) });
    });
    micMute.addEventListener('click', async () => {
      if (!invoke || !lastAudio) return;
      await invoke('set_mic_mute', { muted: !lastAudio.mic_muted });
      loadAudio();
    });
    view.querySelector('#vol-refresh').addEventListener('click', loadAudio);
    loadAudio();
  }

  function bindClipboard(view) {
    const input = view.querySelector('#clip-search');
    const list = view.querySelector('#clip-list');
    input.value = clipQuery;

    function render() {
      const q = clipQuery.trim().toLowerCase();
      const sorted = [...state.clipboard].sort((a, b) => Number(b.pinned) - Number(a.pinned));
      const filtered = sorted.filter((c) => !q || (c.title + ' ' + c.text).toLowerCase().includes(q));
      list.replaceChildren();
      if (filtered.length === 0) {
        const empty = document.createElement('div');
        empty.className = 'empty-msg';
        empty.textContent = q ? 'No matches' : 'Clipboard history empty — click Capture';
        list.append(empty);
        return;
      }
      for (const item of filtered) {
        const card = document.createElement('div');
        card.className = 'clip-item';
        const txt = document.createElement('div');
        txt.className = 'clip-item-text';
        txt.textContent = item.title;

        const foot = document.createElement('div');
        foot.className = 'clip-item-foot';
        const meta = document.createElement('span');
        meta.textContent = item.meta;

        const actions = document.createElement('div');
        actions.className = 'clip-actions';

        const pinBtn = document.createElement('button');
        pinBtn.type = 'button';
        pinBtn.className = 'clip-act-btn' + (item.pinned ? ' pin-on' : '');
        pinBtn.textContent = item.pinned ? 'Pinned' : 'Pin';
        pinBtn.addEventListener('click', (e) => {
          e.stopPropagation();
          item.pinned = !item.pinned;
          item.meta = item.pinned ? 'Pinned' : 'Clipboard';
          save();
          render();
        });

        const taskBtn = document.createElement('button');
        taskBtn.type = 'button';
        taskBtn.className = 'clip-act-btn';
        taskBtn.textContent = '→ Task';
        taskBtn.addEventListener('click', (e) => {
          e.stopPropagation();
          state.tasks.unshift({
            id: 't-' + Date.now(),
            title: item.title,
            tag: '',
            done: false,
          });
          save();
          showTab('tasks');
          showToast('Added task');
        });

        actions.append(pinBtn, taskBtn);
        foot.append(meta, actions);
        card.append(txt, foot);
        card.addEventListener('click', async () => {
          const ok = await copyToClipboard(item.text);
          showToast(ok ? 'Copied to clipboard' : 'Copy failed');
        });
        list.append(card);
      }
    }

    input.addEventListener('input', () => {
      clipQuery = input.value;
      render();
    });

    view.querySelector('#clip-sync').addEventListener('click', async () => {
      if (!invoke) return;
      const text = await invoke('read_system_clipboard').catch(() => null);
      if (!text) {
        showToast('Clipboard empty or protected');
        return;
      }
      if (!state.clipboard.some((c) => c.text === text)) {
        state.clipboard.unshift({
          id: 'c-' + Date.now(),
          title: text.slice(0, 80),
          meta: 'Just now',
          text,
          pinned: false,
        });
        state.clipboard = state.clipboard.slice(0, 40);
        save();
        render();
        showToast('Captured system clipboard');
      } else {
        showToast('Already in history');
      }
    });

    view.querySelector('#clip-clear').addEventListener('click', () => {
      state.clipboard = state.clipboard.filter((c) => c.pinned);
      save();
      render();
      showToast('Cleared unpinned history');
    });

    render();
  }

  // ---------- CALCULATOR (safe parser, no eval) ----------

  function evaluateExpression(expr) {
    const tokens = [];
    let i = 0;
    while (i < expr.length) {
      const ch = expr[i];
      if (ch === ' ') { i += 1; continue; }
      if ('+-*/()%'.includes(ch)) {
        tokens.push(ch);
        i += 1;
        continue;
      }
      if ((ch >= '0' && ch <= '9') || ch === '.') {
        let num = '';
        while (i < expr.length && ((expr[i] >= '0' && expr[i] <= '9') || expr[i] === '.')) {
          num += expr[i];
          i += 1;
        }
        const val = Number(num);
        if (!Number.isFinite(val)) throw new Error('Invalid number');
        tokens.push(val);
        continue;
      }
      throw new Error('Invalid char');
    }

    let pos = 0;
    function parseExpr() {
      let val = parseTerm();
      while (tokens[pos] === '+' || tokens[pos] === '-') {
        const op = tokens[pos++];
        const rhs = parseTerm();
        val = op === '+' ? val + rhs : val - rhs;
      }
      return val;
    }
    function parseTerm() {
      let val = parseFactor();
      while (tokens[pos] === '*' || tokens[pos] === '/' || tokens[pos] === '%') {
        const op = tokens[pos++];
        const rhs = parseFactor();
        if (op === '*') val *= rhs;
        else if (op === '/') {
          if (rhs === 0) throw new Error('Div by 0');
          val /= rhs;
        } else {
          val %= rhs;
        }
      }
      return val;
    }
    function parseFactor() {
      if (tokens[pos] === '-') { pos += 1; return -parseFactor(); }
      if (tokens[pos] === '+') { pos += 1; return parseFactor(); }
      if (tokens[pos] === '(') {
        pos += 1;
        const val = parseExpr();
        if (tokens[pos] !== ')') throw new Error('Missing )');
        pos += 1;
        return val;
      }
      const val = tokens[pos++];
      if (typeof val !== 'number') throw new Error('Syntax');
      return val;
    }
    const res = parseExpr();
    if (pos !== tokens.length || !Number.isFinite(res)) throw new Error('Syntax');
    return Math.round(res * 1e9) / 1e9;
  }

  function bindCalculator(view) {
    const exprEl = view.querySelector('#calc-expr');
    const resEl = view.querySelector('#calc-result');
    const tapeEl = view.querySelector('#calc-tape');

    function renderCalc() {
      exprEl.textContent = calcExpr || '0';
      resEl.textContent = calcResult;
      tapeEl.replaceChildren();
      for (const line of calcTape.slice(-2)) {
        const d = document.createElement('div');
        d.className = 'calc-tape-line';
        d.textContent = line;
        tapeEl.append(d);
      }
    }

    function pressKey(k) {
      if (k === 'clear') {
        calcExpr = '';
        calcResult = '0';
      } else if (k === 'back') {
        calcExpr = calcExpr.slice(0, -1);
      } else if (k === '=') {
        if (!calcExpr) return;
        try {
          const val = evaluateExpression(calcExpr);
          calcTape.push(calcExpr + ' = ' + val);
          calcResult = String(val);
          calcExpr = String(val);
        } catch (_) {
          calcResult = 'Error';
        }
      } else {
        if (calcResult === 'Error') calcResult = '0';
        calcExpr += k;
      }
      renderCalc();
    }

    view.querySelector('#calc-keys').addEventListener('click', (e) => {
      const btn = e.target.closest('button[data-k]');
      if (btn) pressKey(btn.dataset.k);
    });
    view.querySelector('#calc-copy').addEventListener('click', async () => {
      const ok = await copyToClipboard(calcResult);
      showToast(ok ? 'Copied ' + calcResult : 'Copy failed');
    });
    view._calcPress = pressKey;
    renderCalc();
  }

  // ---------- REVENUE ----------

  function bindRevenue(view) {
    const badge = view.querySelector('#rev-badge');
    const body = view.querySelector('#rev-body');
    const toggleBtn = view.querySelector('#rev-config-toggle');
    const reloadBtn = view.querySelector('#rev-reload');

    async function renderRevenue() {
      const revState = invoke
        ? await invoke('load_revenue_source').catch(() => null)
        : null;

      if (revConfigOpen) {
        badge.textContent = 'Configure Data Source';
        badge.classList.remove('live');
        body.innerHTML =
          '<div class="cc-card rev-config-form">' +
          '<label class="setting-field"><span>Local JSON Source Path</span><input id="rev-path-input" type="text" placeholder="~/.config/com.mello.poc/revenue.json" /></label>' +
          '<div class="settings-actions">' +
          '<button class="btn-blue" id="rev-save-path" type="button">Save Path</button>' +
          '<button class="pill-btn" id="rev-write-sample" type="button">Create Local Sample JSON</button>' +
          '</div>' +
          '</div>';
        const pathInput = body.querySelector('#rev-path-input');
        pathInput.value = backendSettings.revenue_source || (revState?.source_path ?? '');
        body.querySelector('#rev-save-path').addEventListener('click', async () => {
          if (!invoke) return;
          backendSettings = await invoke('update_settings', {
            patch: { revenue_source: pathInput.value },
          });
          revConfigOpen = false;
          renderRevenue();
        });
        body.querySelector('#rev-write-sample').addEventListener('click', async () => {
          if (!invoke) return;
          await invoke('save_revenue_source', {
            payload: {
              source_name: 'Local Metrics JSON',
              currency: '$',
              mrr: 4820,
              today: 310,
              growth_pct: 14.2,
              customers: 128,
              series: [2100, 2650, 3100, 3450, 3980, 4410, 4820],
            },
          });
          revConfigOpen = false;
          showToast('Saved local revenue.json');
          renderRevenue();
        });
        return;
      }

      if (!revState || !revState.configured || !revState.data) {
        badge.textContent = revState?.error ? 'Source error' : 'No data source connected';
        badge.classList.remove('live');
        body.innerHTML =
          '<div class="cc-card rev-empty-card">' +
          '<div><div style="font-weight:600;margin-bottom:3px">Connect a local JSON revenue source</div>' +
          '<div style="font-size:11px;color:var(--muted)" id="rev-err-msg"></div></div>' +
          '<button class="btn-blue" id="rev-open-setup" type="button">Configure</button>' +
          '</div>';
        body.querySelector('#rev-err-msg').textContent =
          revState?.error || 'Point to a local JSON file or create a sample revenue.json to preview.';
        body.querySelector('#rev-open-setup').addEventListener('click', () => {
          revConfigOpen = true;
          renderRevenue();
        });
        return;
      }

      const d = revState.data;
      badge.textContent = 'Connected · ' + d.source_name;
      badge.classList.add('live');
      const maxVal = Math.max(1, ...(d.series || [1]));

      const kpis = document.createElement('div');
      kpis.className = 'rev-kpis';
      for (const [label, val, green] of [
        ['MRR', d.currency + d.mrr.toLocaleString(), false],
        ['Today', d.currency + d.today.toLocaleString(), false],
        ['Growth', '+' + d.growth_pct + '%', true],
      ]) {
        const card = document.createElement('div');
        card.className = 'cc-card rev-kpi';
        const l = document.createElement('div');
        l.className = 'rev-kpi-label';
        l.textContent = label;
        const v = document.createElement('div');
        v.className = 'rev-kpi-val';
        if (green) v.style.color = 'var(--green)';
        v.textContent = val;
        card.append(l, v);
        kpis.append(card);
      }

      const chart = document.createElement('div');
      chart.className = 'cc-card rev-chart-card';
      const bars = document.createElement('div');
      bars.className = 'rev-bars';
      for (const val of d.series || []) {
        const bar = document.createElement('div');
        bar.className = 'rev-bar';
        bar.style.height = Math.max(12, Math.round((val / maxVal) * 100)) + '%';
        bars.append(bar);
      }
      chart.append(bars);
      body.replaceChildren(kpis, chart);
    }

    toggleBtn.addEventListener('click', () => {
      revConfigOpen = !revConfigOpen;
      renderRevenue();
    });
    reloadBtn.addEventListener('click', renderRevenue);
    renderRevenue();
  }

  // ---------- FOCUS, TASKS, NOTES, CALENDAR, APPS, SEARCH, SETTINGS ----------

  function bindFocus(view) {
    view.querySelector('#timer-toggle').addEventListener('click', toggleTimer);
    view.querySelector('#timer-skip').addEventListener('click', () => {
      const t = state.timer;
      if (t.mode === 'focus') t.session = (t.session % t.sessions) + 1;
      t.mode = NEXT_MODE[t.mode] || 'focus';
      t.remaining = MODES[t.mode];
      t.totalSeconds = MODES[t.mode];
      if (t.running) {
        t.endAt = Date.now() + t.remaining * 1000;
        t.lastTick = Date.now();
      }
      save();
      patchTimerUI();
      updatePill();
    });
    view.querySelectorAll('.seg-btn').forEach((btn) => {
      btn.addEventListener('click', () => {
        const mode = btn.dataset.mode;
        if (!MODES[mode]) return;
        state.timer.mode = mode;
        state.timer.remaining = MODES[mode];
        state.timer.totalSeconds = MODES[mode];
        if (state.timer.running) {
          state.timer.endAt = Date.now() + state.timer.remaining * 1000;
          state.timer.lastTick = Date.now();
        }
        save();
        patchTimerUI();
        updatePill();
      });
    });

    const customInput = view.querySelector('#timer-custom-mins');
    const customSetBtn = view.querySelector('#timer-custom-set');
    const applyCustomTime = () => {
      const mins = Math.round(Number(customInput.value));
      if (!Number.isFinite(mins) || mins < 1 || mins > 240) {
        showToast('Enter 1 to 240 minutes');
        return;
      }
      const secs = mins * 60;
      state.timer.mode = 'custom';
      state.timer.totalSeconds = secs;
      state.timer.remaining = secs;
      if (state.timer.running) {
        state.timer.endAt = Date.now() + secs * 1000;
        state.timer.lastTick = Date.now();
      }
      customInput.value = '';
      save();
      patchTimerUI();
      updatePill();
      showToast('Timer set to ' + mins + 'm');
    };
    customSetBtn.addEventListener('click', applyCustomTime);
    customInput.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        applyCustomTime();
      }
    });
    patchTimerUI();
  }

  function bindTasks(view) {
    const input = view.querySelector('#task-add-input');
    const list = view.querySelector('#task-list');
    const count = view.querySelector('#task-count');

    function render() {
      const done = state.tasks.filter((t) => t.done).length;
      count.textContent = done + ' / ' + state.tasks.length + ' done';
      list.replaceChildren();
      if (state.tasks.length === 0) {
        list.innerHTML = '<div class="empty-msg">No tasks yet</div>';
        return;
      }
      for (const task of state.tasks) {
        const row = document.createElement('div');
        row.className = 'task-item';
        const chk = document.createElement('button');
        chk.type = 'button';
        chk.className = 'task-check' + (task.done ? ' checked' : '');
        chk.textContent = task.done ? '✓' : '';
        chk.addEventListener('click', () => {
          task.done = !task.done;
          save();
          render();
        });

        const titleBtn = document.createElement('button');
        titleBtn.type = 'button';
        titleBtn.className = 'task-title-btn' + (task.done ? ' done' : '');
        titleBtn.textContent = task.title;
        titleBtn.addEventListener('click', () => {
          state.focusTaskId = task.id;
          save();
          render();
          showToast('Linked to Focus: ' + task.title);
        });

        row.append(chk, titleBtn);
        if (!task.done && task.id === state.focusTaskId) {
          const b = document.createElement('span');
          b.className = 'task-badge';
          b.textContent = 'Focus';
          row.append(b);
        }
        list.append(row);
      }
    }

    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && input.value.trim()) {
        state.tasks.unshift({
          id: 't-' + Date.now(),
          title: input.value.trim(),
          tag: '',
          done: false,
        });
        input.value = '';
        save();
        render();
      }
    });
    render();
  }

  function bindNotes(view) {
    const input = view.querySelector('#notes-search');
    const list = view.querySelector('#note-list');
    input.value = notesQuery;

    function render() {
      const q = notesQuery.trim().toLowerCase();
      const notes = state.notes.filter(
        (n) => !q || (n.title + ' ' + n.desc).toLowerCase().includes(q),
      );
      list.replaceChildren();
      if (notes.length === 0) {
        list.innerHTML = '<div class="empty-msg">No matching notes — click + Save Note</div>';
        return;
      }
      for (const note of notes) {
        const card = document.createElement('div');
        card.className = 'clip-item';
        const title = document.createElement('div');
        title.className = 'clip-item-text';
        title.textContent = note.title;
        const foot = document.createElement('div');
        foot.className = 'clip-item-foot';
        const desc = document.createElement('span');
        desc.textContent = note.desc.slice(0, 36);
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'clip-act-btn';
        btn.textContent = '→ Task';
        btn.addEventListener('click', () => {
          state.tasks.unshift({ id: 't-' + Date.now(), title: note.title, tag: note.tag || '', done: false });
          save();
          showTab('tasks');
        });
        foot.append(desc, btn);
        card.append(title, foot);
        list.append(card);
      }
    }

    input.addEventListener('input', () => {
      notesQuery = input.value;
      render();
    });
    view.querySelector('#notes-add-btn').addEventListener('click', () => {
      const text = input.value.trim();
      if (!text) return;
      state.notes.unshift({ id: 'n-' + Date.now(), title: text, desc: 'Saved note', tag: '#quick' });
      notesQuery = '';
      input.value = '';
      save();
      render();
    });
    render();
  }

  function parseIsoDate(iso) {
    const [y, m, d] = iso.split('-').map(Number);
    return new Date(y, (m || 1) - 1, d || 1);
  }

  async function bindCalendar(view) {
    const strip = view.querySelector('#date-strip');
    const timeline = view.querySelector('#timeline');
    const titleEl = view.querySelector('#cal-title');
    const dateEl = view.querySelector('#cal-date');
    const picker = view.querySelector('#cal-jump-date');
    const form = view.querySelector('#cal-form');
    const addToggle = view.querySelector('#cal-add-toggle');
    const cancelBtn = view.querySelector('#cal-cancel-btn');
    const titleInput = view.querySelector('#cal-ev-title');
    const timeInput = view.querySelector('#cal-ev-time');
    const remindSelect = view.querySelector('#cal-ev-remind');
    const notesInput = view.querySelector('#cal-ev-notes');

    let formOpen = false;

    async function loadCalendar() {
      if (invoke) {
        calendarEvents = await invoke('list_calendar_events').catch(() => calendarEvents);
      }
      render();
    }

    function render() {
      const todayIso = isoOf(new Date());
      const sel = parseIsoDate(selectedDate);
      const start = new Date(sel);
      start.setDate(sel.getDate() - sel.getDay());
      const days = Array.from({ length: 7 }, (_, i) => {
        const d = new Date(start);
        d.setDate(start.getDate() + i);
        return d;
      });

      const isToday = selectedDate === todayIso;
      titleEl.textContent = MONTHS[sel.getMonth()] + ' ' + sel.getFullYear();
      dateEl.textContent = (isToday ? 'Today · ' : '') + formatDateShort(sel);
      picker.value = selectedDate;

      form.hidden = !formOpen;
      timeline.hidden = formOpen;
      addToggle.textContent = formOpen ? 'Close' : '+ Schedule';

      strip.replaceChildren();
      days.forEach((d, idx) => {
        const dIso = isoOf(d);
        const hasEv = calendarEvents.some((ev) => ev.date === dIso);
        const b = document.createElement('button');
        b.type = 'button';
        b.className =
          'date-cell' +
          (dIso === selectedDate ? ' active' : '') +
          (hasEv ? ' has-event' : '');
        const dayEl = document.createElement('span');
        dayEl.textContent = DAY_LETTERS[idx];
        const numEl = document.createElement('strong');
        numEl.textContent = String(d.getDate());
        b.append(dayEl, numEl);
        b.addEventListener('click', () => {
          selectedDate = dIso;
          render();
        });
        strip.append(b);
      });

      timeline.replaceChildren();
      const events = calendarEvents.filter((ev) => ev.date === selectedDate);
      if (events.length === 0) {
        const empty = document.createElement('div');
        empty.className = 'empty-msg';
        empty.textContent = 'No events — click + Schedule';
        timeline.append(empty);
        return;
      }

      for (const ev of events) {
        const row = document.createElement('div');
        row.className = 'cal-event-row' + (ev.remind && !ev.reminded ? ' is-active' : '');
        const info = document.createElement('div');
        info.style.minWidth = '0';
        const strong = document.createElement('strong');
        strong.style.fontSize = '11.5px';
        strong.textContent = ev.time + ' · ' + ev.title;
        info.append(strong);
        if (ev.notes) {
          const sub = document.createElement('div');
          sub.style.fontSize = '10px';
          sub.style.color = 'var(--muted)';
          sub.textContent = ev.notes;
          info.append(sub);
        }

        const acts = document.createElement('div');
        acts.className = 'cal-ev-actions';

        if (ev.notes && /^https?:\/\//i.test(ev.notes.trim())) {
          const j = document.createElement('button');
          j.type = 'button';
          j.className = 'pill-btn';
          j.textContent = 'Join';
          j.addEventListener('click', () => window.open(ev.notes.trim(), '_blank'));
          acts.append(j);
        }

        const bell = document.createElement('button');
        bell.type = 'button';
        bell.className =
          'cal-bell-btn' + (ev.reminded ? ' done' : ev.remind ? ' on' : '');
        bell.textContent = ev.reminded ? '✓' : ev.remind ? '🔔' : '🔕';
        bell.title = ev.reminded
          ? 'Reminded — click to reset'
          : ev.remind
            ? 'Reminder active'
            : 'Reminder off';
        bell.addEventListener('click', async () => {
          if (!invoke) return;
          calendarEvents = await invoke('toggle_calendar_remind', { id: ev.id });
          render();
        });

        const del = document.createElement('button');
        del.type = 'button';
        del.className = 'cal-bell-btn';
        del.textContent = '×';
        del.title = 'Delete event';
        del.addEventListener('click', async () => {
          if (!invoke) return;
          calendarEvents = await invoke('delete_calendar_event', { id: ev.id });
          render();
        });

        acts.append(bell, del);
        row.append(info, acts);
        timeline.append(row);
      }
    }

    function shiftWeek(deltaDays) {
      const d = parseIsoDate(selectedDate);
      d.setDate(d.getDate() + deltaDays);
      selectedDate = isoOf(d);
      render();
    }

    view.querySelector('#cal-prev-wk').addEventListener('click', () => shiftWeek(-7));
    view.querySelector('#cal-next-wk').addEventListener('click', () => shiftWeek(7));
    view.querySelector('#cal-today-btn').addEventListener('click', () => {
      selectedDate = isoOf(new Date());
      render();
    });
    picker.addEventListener('change', () => {
      if (picker.value) {
        selectedDate = picker.value;
        render();
      }
    });
    addToggle.addEventListener('click', () => {
      formOpen = !formOpen;
      render();
      if (formOpen) setTimeout(() => titleInput.focus(), 20);
    });
    cancelBtn.addEventListener('click', () => {
      formOpen = false;
      render();
    });

    form.addEventListener('submit', async (e) => {
      e.preventDefault();
      const title = titleInput.value.trim();
      if (!title || !invoke) return;
      const remindVal = remindSelect.value;
      const remind = remindVal !== 'off';
      const remind_before_min = remind ? Number(remindVal) || 0 : 0;
      try {
        calendarEvents = await invoke('add_calendar_event', {
          event: {
            date: selectedDate,
            time: timeInput.value || '09:00',
            title,
            notes: notesInput.value.trim(),
            remind,
            remind_before_min,
          },
        });
        titleInput.value = '';
        notesInput.value = '';
        formOpen = false;
        showToast('Scheduled for ' + selectedDate);
        render();
      } catch (err) {
        showToast(String(err));
      }
    });

    loadCalendar();
  }

  function bindSpeed(view) {
    const statusEl = view.querySelector('#speed-status');
    const downEl = view.querySelector('#speed-down');
    const upEl = view.querySelector('#speed-up');
    const pingEl = view.querySelector('#speed-ping');
    const runBtn = view.querySelector('#speed-run-btn');
    const pingBtn = view.querySelector('#speed-ping-btn');
    const clearBtn = view.querySelector('#speed-clear');
    const histEl = view.querySelector('#speed-history');

    function renderLatestAndHistory() {
      const latest = state.speedHistory[0];
      if (latest) {
        downEl.textContent = latest.download_mbps != null ? latest.download_mbps.toFixed(1) : '--';
        upEl.textContent = latest.upload_mbps != null ? latest.upload_mbps.toFixed(1) : '--';
        pingEl.textContent = latest.ping_ms != null ? String(Math.round(latest.ping_ms)) : '--';
      } else {
        downEl.textContent = '--';
        upEl.textContent = '--';
        pingEl.textContent = '--';
      }

      histEl.replaceChildren();
      if (state.speedHistory.length === 0) {
        histEl.innerHTML = '<div class="empty-msg">No speed tests yet</div>';
        return;
      }
      for (const item of state.speedHistory) {
        const row = document.createElement('div');
        row.className = 'speed-hist-row';
        const d = item.download_mbps != null ? `${item.download_mbps.toFixed(1)}↓` : '--↓';
        const u = item.upload_mbps != null ? `${item.upload_mbps.toFixed(1)}↑` : '--↑';
        const p = item.ping_ms != null ? `${Math.round(item.ping_ms)}ms` : '--ms';
        row.innerHTML = `<span class="speed-hist-vals">${d} · ${u} · ${p}</span><span class="speed-hist-time">${item.time}</span>`;
        histEl.append(row);
      }
    }

    async function runTest(pingOnly) {
      if (speedRunning) return;
      if (!invoke) {
        showToast('Speed test requires Tauri backend');
        return;
      }
      speedRunning = true;
      runBtn.disabled = true;
      pingBtn.disabled = true;
      statusEl.textContent = pingOnly ? 'Pinging...' : 'Testing...';
      try {
        const res = await invoke('run_speed_test', { pingOnly });
        const now = new Date();
        const time = `${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}`;
        state.speedHistory.unshift({
          download_mbps: res.download_mbps,
          upload_mbps: res.upload_mbps,
          ping_ms: res.ping_ms,
          time,
        });
        state.speedHistory = state.speedHistory.slice(0, 8);
        save();
        renderLatestAndHistory();
        if (res.error) {
          statusEl.textContent = 'Partial';
          showToast(res.error);
        } else {
          statusEl.textContent = res.server || 'Done';
          showToast(pingOnly ? `Ping ${Math.round(res.ping_ms || 0)} ms` : 'Speed test complete');
        }
      } catch (err) {
        statusEl.textContent = 'Error';
        showToast(String(err));
      } finally {
        speedRunning = false;
        runBtn.disabled = false;
        pingBtn.disabled = false;
      }
    }

    runBtn.addEventListener('click', () => runTest(false));
    pingBtn.addEventListener('click', () => runTest(true));
    clearBtn.addEventListener('click', () => {
      state.speedHistory = [];
      save();
      renderLatestAndHistory();
    });

    renderLatestAndHistory();
  }

  function bindFrequent(view) {
    const searchEl = view.querySelector('#freq-search');
    const refreshBtn = view.querySelector('#freq-refresh');
    const listEl = view.querySelector('#freq-list');
    let allApps = [];

    searchEl.value = freqQuery;

    function render() {
      const q = freqQuery.trim().toLowerCase();
      listEl.replaceChildren();
      const filtered = q
        ? allApps.filter(
            (a) =>
              a.name.toLowerCase().includes(q) ||
              a.category.toLowerCase().includes(q) ||
              a.id.toLowerCase().includes(q),
          )
        : allApps.slice(0, 24);

      if (filtered.length === 0) {
        listEl.innerHTML = '<div class="empty-msg">No matching apps</div>';
        return;
      }

      for (const app of filtered) {
        const card = document.createElement('div');
        card.className = 'freq-item';

        const launchBtn = document.createElement('button');
        launchBtn.type = 'button';
        launchBtn.className = 'freq-launch-btn';
        launchBtn.title = `Launch ${app.name}`;

        const badge = document.createElement('span');
        badge.className = 'freq-badge' + (app.running ? ' running' : '');
        badge.textContent = app.name.slice(0, 1).toUpperCase();

        const meta = document.createElement('div');
        meta.className = 'freq-meta';

        const nameEl = document.createElement('div');
        nameEl.className = 'freq-name';
        nameEl.textContent = app.name;

        const subEl = document.createElement('div');
        subEl.className = 'freq-sub';
        const parts = [];
        if (app.count > 0) parts.push(`${app.count}×`);
        if (app.running) parts.push('Running');
        parts.push(app.category);
        subEl.textContent = parts.join(' · ');

        meta.append(nameEl, subEl);
        launchBtn.append(badge, meta);
        launchBtn.addEventListener('click', async () => {
          if (!invoke) return;
          try {
            allApps = await invoke('launch_desktop_app', { id: app.id });
            showToast(`Launched ${app.name}`);
            render();
          } catch (err) {
            showToast(String(err));
          }
        });

        const pinBtn = document.createElement('button');
        pinBtn.type = 'button';
        pinBtn.className = 'freq-pin-btn' + (app.pinned ? ' pinned' : '');
        pinBtn.title = app.pinned ? 'Unpin app' : 'Pin app';
        pinBtn.textContent = app.pinned ? '★' : '☆';
        pinBtn.addEventListener('click', async () => {
          if (!invoke) return;
          try {
            allApps = await invoke('toggle_pin_desktop_app', { id: app.id });
            render();
          } catch (err) {
            showToast(String(err));
          }
        });

        card.append(launchBtn, pinBtn);
        listEl.append(card);
      }
    }

    async function load() {
      if (!invoke) {
        listEl.innerHTML = '<div class="empty-msg">Requires Tauri backend</div>';
        return;
      }
      try {
        allApps = await invoke('list_frequent_apps');
        render();
      } catch (err) {
        listEl.innerHTML = `<div class="empty-msg">${String(err)}</div>`;
      }
    }

    searchEl.addEventListener('input', () => {
      freqQuery = searchEl.value;
      render();
    });
    refreshBtn.addEventListener('click', load);
    load();
  }

  function bindRoulette(view) {
    const promptEl = view.querySelector('#roulette-prompt');
    const optInput = view.querySelector('#roulette-option-input');
    const addBtn = view.querySelector('#roulette-add-btn');
    const clearBtn = view.querySelector('#roulette-clear');
    const chipsEl = view.querySelector('#roulette-options');
    const svgEl = view.querySelector('#roulette-svg');
    const resultEl = view.querySelector('#roulette-result');
    const spinBtn = view.querySelector('#roulette-spin-btn');

    const PALETTE = ['#0a84ff', '#30d158', '#ffb830', '#7d67ff', '#ff5c6c', '#38bdf8', '#34d399', '#f472b6'];
    const PRESETS = {
      yesno: ['Yes', 'No'],
      food: ['Pizza', 'Ramen', 'Tacos', 'Salad', 'Burgers'],
      break: ['Walk 10m', 'Coffee', 'Stretch', 'Water', 'Power Nap'],
    };

    promptEl.value = state.roulettePrompt || '';
    svgEl.style.transform = `rotate(${rouletteAngle}deg)`;

    function addOptionsFromText(raw) {
      const items = raw
        .split(',')
        .map((s) => s.trim())
        .filter(Boolean);
      if (items.length === 0) return;
      for (const item of items) {
        if (!state.rouletteOptions.includes(item)) {
          state.rouletteOptions.push(item);
        }
      }
      save();
      render();
    }

    function drawWheel() {
      const opts = state.rouletteOptions;
      svgEl.replaceChildren();
      const ns = 'http://www.w3.org/2000/svg';
      if (opts.length === 0) {
        const c = document.createElementNS(ns, 'circle');
        c.setAttribute('cx', '60');
        c.setAttribute('cy', '60');
        c.setAttribute('r', '56');
        c.setAttribute('fill', 'rgba(255,255,255,0.06)');
        c.setAttribute('stroke', 'rgba(255,255,255,0.14)');
        c.setAttribute('stroke-width', '2');
        svgEl.append(c);
        return;
      }

      if (opts.length === 1) {
        const c = document.createElementNS(ns, 'circle');
        c.setAttribute('cx', '60');
        c.setAttribute('cy', '60');
        c.setAttribute('r', '56');
        c.setAttribute('fill', PALETTE[0]);
        svgEl.append(c);
      } else {
        const step = (2 * Math.PI) / opts.length;
        for (let i = 0; i < opts.length; i++) {
          const a0 = i * step - Math.PI / 2;
          const a1 = (i + 1) * step - Math.PI / 2;
          const x0 = 60 + 56 * Math.cos(a0);
          const y0 = 60 + 56 * Math.sin(a0);
          const x1 = 60 + 56 * Math.cos(a1);
          const y1 = 60 + 56 * Math.sin(a1);
          const large = step > Math.PI ? 1 : 0;

          const path = document.createElementNS(ns, 'path');
          path.setAttribute('d', `M60,60 L${x0.toFixed(2)},${y0.toFixed(2)} A56,56 0 ${large},1 ${x1.toFixed(2)},${y1.toFixed(2)} Z`);
          path.setAttribute('fill', PALETTE[i % PALETTE.length]);
          path.setAttribute('stroke', 'rgba(11,12,16,0.7)');
          path.setAttribute('stroke-width', '1.2');
          svgEl.append(path);
        }
      }

      const hub = document.createElementNS(ns, 'circle');
      hub.setAttribute('cx', '60');
      hub.setAttribute('cy', '60');
      hub.setAttribute('r', '10');
      hub.setAttribute('fill', '#0b0c10');
      hub.setAttribute('stroke', 'rgba(255,255,255,0.28)');
      hub.setAttribute('stroke-width', '2');
      svgEl.append(hub);
    }

    function render() {
      chipsEl.replaceChildren();
      state.rouletteOptions.forEach((opt, idx) => {
        const chip = document.createElement('div');
        chip.className = 'roulette-chip';
        const dot = document.createElement('span');
        dot.style.cssText = `width:6px;height:6px;border-radius:99px;flex-shrink:0;background:${PALETTE[idx % PALETTE.length]}`;
        const label = document.createElement('span');
        label.textContent = opt;
        const rm = document.createElement('button');
        rm.type = 'button';
        rm.textContent = '×';
        rm.title = 'Remove';
        rm.addEventListener('click', () => {
          state.rouletteOptions.splice(idx, 1);
          save();
          render();
        });
        chip.append(dot, label, rm);
        chipsEl.append(chip);
      });
      drawWheel();
    }

    promptEl.addEventListener('input', () => {
      state.roulettePrompt = promptEl.value;
      save();
    });

    addBtn.addEventListener('click', () => {
      addOptionsFromText(optInput.value);
      optInput.value = '';
      optInput.focus();
    });

    optInput.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        addOptionsFromText(optInput.value);
        optInput.value = '';
      }
    });

    clearBtn.addEventListener('click', () => {
      state.rouletteOptions = [];
      save();
      resultEl.classList.remove('winner');
      resultEl.textContent = 'Add options & spin';
      render();
    });

    for (const btn of view.querySelectorAll('[data-preset]')) {
      btn.addEventListener('click', () => {
        const kind = btn.dataset.preset;
        if (kind === 'tasks') {
          const undone = state.tasks.filter((t) => !t.done).map((t) => t.title);
          state.rouletteOptions = undone.length ? undone : state.tasks.map((t) => t.title);
        } else if (PRESETS[kind]) {
          state.rouletteOptions = [...PRESETS[kind]];
        }
        save();
        resultEl.classList.remove('winner');
        resultEl.textContent = 'Ready to spin';
        render();
      });
    }

    spinBtn.addEventListener('click', () => {
      if (rouletteSpinning) return;
      const opts = state.rouletteOptions;
      if (opts.length === 0) {
        showToast('Add at least one option');
        return;
      }
      rouletteSpinning = true;
      spinBtn.disabled = true;
      resultEl.classList.remove('winner');
      resultEl.textContent = 'Spinning...';

      const winIdx = Math.floor(Math.random() * opts.length);
      const sliceDeg = 360 / opts.length;
      const targetCenter = winIdx * sliceDeg + sliceDeg / 2;
      // Rotate so targetCenter aligns with 0deg (top pointer)
      const desiredMod = (360 - targetCenter) % 360;
      const currentMod = ((rouletteAngle % 360) + 360) % 360;
      const delta = (desiredMod - currentMod + 360) % 360;
      rouletteAngle += 360 * 5 + delta;
      svgEl.style.transform = `rotate(${rouletteAngle}deg)`;

      setTimeout(() => {
        rouletteSpinning = false;
        spinBtn.disabled = false;
        const winner = opts[winIdx];
        const prefix = state.roulettePrompt.trim() ? `${state.roulettePrompt.trim()}: ` : '';
        resultEl.textContent = winner;
        resultEl.title = `${prefix}${winner}`;
        resultEl.classList.add('winner');
        showToast(`Decision: ${winner}`);
      }, 2450);
    });

    render();
  }

  function bindApps(view) {
    const grid = view.querySelector('#apps-grid');
    const keys = ['home', 'music', 'volume', 'clipboard', 'calculator', 'revenue', 'focus', 'tasks', 'notes', 'calendar', 'speed', 'frequent', 'roulette', 'settings', 'search'];
    for (const key of keys) {
      const mod = MODULES[key];
      const tile = document.createElement('button');
      tile.type = 'button';
      tile.className = 'app-tile';
      tile.innerHTML = mod.icon + '<span>' + mod.title + '</span>';
      tile.addEventListener('click', () => showTab(key));
      grid.append(tile);
    }
  }

  function bindSearch(view) {
    const input = view.querySelector('#global-search');
    const list = view.querySelector('#search-results');
    input.value = searchQuery;
    setTimeout(() => input.focus(), 20);

    function render() {
      const q = searchQuery.trim().toLowerCase();
      list.replaceChildren();
      const items = [];
      for (const [k, mod] of Object.entries(MODULES)) {
        if (k === 'search' || k === 'apps') continue;
        if (!q || mod.title.toLowerCase().includes(q)) {
          items.push({ label: mod.title, kind: 'Module', action: () => showTab(k) });
        }
      }
      for (const t of state.tasks) {
        if (!q || t.title.toLowerCase().includes(q)) {
          items.push({ label: t.title, kind: 'Task', action: () => showTab('tasks') });
        }
      }
      for (const n of state.notes) {
        if (!q || n.title.toLowerCase().includes(q)) {
          items.push({ label: n.title, kind: 'Note', action: () => showTab('notes') });
        }
      }
      for (const c of state.clipboard) {
        if (!q || c.title.toLowerCase().includes(q)) {
          items.push({ label: c.title, kind: 'Clip', action: () => showTab('clipboard') });
        }
      }
      if (items.length === 0) {
        list.innerHTML = '<div class="empty-msg">No matches</div>';
        return;
      }
      for (const it of items.slice(0, 12)) {
        const row = document.createElement('button');
        row.type = 'button';
        row.className = 'task-item';
        const badge = document.createElement('span');
        badge.className = 'task-badge';
        badge.textContent = it.kind;
        const lbl = document.createElement('span');
        lbl.className = 'task-title-btn';
        lbl.textContent = it.label;
        row.append(badge, lbl);
        row.addEventListener('click', it.action);
        list.append(row);
      }
    }

    input.addEventListener('input', () => {
      searchQuery = input.value;
      render();
    });
    render();
  }

  function bindSettings(view) {
    const wEl = view.querySelector('#set-w');
    const hEl = view.querySelector('#set-h');
    const yEl = view.querySelector('#set-y');
    const cityEl = view.querySelector('#set-city');
    const adpEl = view.querySelector('#set-adaptive');
    const colEl = view.querySelector('#set-autocollapse');
    const h24El = view.querySelector('#set-24h');

    wEl.value = String(backendSettings.panel?.width ?? 500);
    hEl.value = String(backendSettings.panel?.height ?? 240);
    yEl.value = String(backendSettings.edge_offset?.y ?? 8);
    cityEl.value = backendSettings.weather_city || 'Bole, ET';
    adpEl.checked = Boolean(backendSettings.adaptive_size);
    colEl.checked = Boolean(backendSettings.auto_collapse);
    h24El.checked = Boolean(backendSettings.use_24h);

    const themeBtns = Array.from(view.querySelectorAll('.theme-swatch'));
    const accentEl = view.querySelector('#set-accent');
    const accentResetBtn = view.querySelector('#set-accent-reset');

    const syncThemeUi = () => {
      const activeTheme = THEME_ACCENTS[backendSettings.theme] ? backendSettings.theme : 'obsidian';
      for (const btn of themeBtns) {
        btn.classList.toggle('active', btn.dataset.theme === activeTheme);
      }
      accentEl.value = backendSettings.accent_color || THEME_ACCENTS[activeTheme];
    };
    syncThemeUi();

    for (const btn of themeBtns) {
      btn.addEventListener('click', async () => {
        const nextTheme = btn.dataset.theme || 'obsidian';
        backendSettings.theme = nextTheme;
        applyTheme(nextTheme, backendSettings.accent_color);
        syncThemeUi();
        if (invoke) {
          backendSettings = await invoke('update_settings', { patch: { theme: nextTheme } });
          applyTheme(backendSettings.theme, backendSettings.accent_color);
          syncThemeUi();
        }
        showToast('Theme: ' + nextTheme);
      });
    }

    accentEl.addEventListener('input', () => {
      backendSettings.accent_color = accentEl.value;
      applyTheme(backendSettings.theme, backendSettings.accent_color);
    });

    accentEl.addEventListener('change', async () => {
      const nextAccent = accentEl.value;
      backendSettings.accent_color = nextAccent;
      applyTheme(backendSettings.theme, nextAccent);
      if (invoke) {
        backendSettings = await invoke('update_settings', { patch: { accent_color: nextAccent } });
        applyTheme(backendSettings.theme, backendSettings.accent_color);
      }
      showToast('Accent updated');
    });

    accentResetBtn.addEventListener('click', async () => {
      backendSettings.accent_color = null;
      applyTheme(backendSettings.theme, null);
      syncThemeUi();
      if (invoke) {
        backendSettings = await invoke('update_settings', { patch: { accent_color: '' } });
        applyTheme(backendSettings.theme, backendSettings.accent_color);
        syncThemeUi();
      }
      showToast('Accent reset');
    });

    const applySettings = async () => {
      const patch = {
        panel_width: Number(wEl.value) || 500,
        panel_height: Number(hEl.value) || 240,
        top_margin: Number(yEl.value) || 8,
        weather_city: cityEl.value.trim() || 'Bole, ET',
        adaptive_size: adpEl.checked,
        auto_collapse: colEl.checked,
        use_24h: h24El.checked,
      };
      if (invoke) {
        backendSettings = await invoke('update_settings', { patch });
      }
      showToast('Settings applied');
    };

    view.querySelector('#set-save').addEventListener('click', applySettings);

    view.addEventListener('keydown', (e) => {
      if (e.key !== 'Enter') return;
      if (e.target && e.target.tagName === 'BUTTON' && e.target.id !== 'set-save') return;
      e.preventDefault();
      applySettings();
    });

    view.querySelector('#set-reset-pos').addEventListener('click', async () => {
      if (invoke) await invoke('reset_position');
      showToast('Centered at top edge');
    });

    view.querySelector('#set-hide').addEventListener('click', () => hideToTray());
  }

  // ---------- TAB ROUTING ----------

  function showTab(name) {
    if (!MODULES[name]) name = 'home';
    const tpl = document.getElementById('tpl-' + name);
    if (!tpl) return;
    const view = tpl.content.firstElementChild.cloneNode(true);
    host.replaceChildren(view);

    state.tab = name;
    save();
    document.body.dataset.tab = name;

    const mod = MODULES[name];
    if (topTitleEl) topTitleEl.textContent = mod.title;
    if (topIconEl) topIconEl.innerHTML = mod.icon;

    for (const item of dockItems) {
      item.classList.toggle('active', item.dataset.tab === name);
    }

    if (name === 'home') bindHome(view);
    else if (name === 'music') bindMusic(view);
    else if (name === 'volume') bindVolume(view);
    else if (name === 'clipboard') bindClipboard(view);
    else if (name === 'calculator') bindCalculator(view);
    else if (name === 'revenue') bindRevenue(view);
    else if (name === 'focus') bindFocus(view);
    else if (name === 'tasks') bindTasks(view);
    else if (name === 'notes') bindNotes(view);
    else if (name === 'calendar') bindCalendar(view);
    else if (name === 'speed') bindSpeed(view);
    else if (name === 'frequent') bindFrequent(view);
    else if (name === 'roulette') bindRoulette(view);
    else if (name === 'apps') bindApps(view);
    else if (name === 'search') bindSearch(view);
    else if (name === 'settings') bindSettings(view);
  }

  // ---------- WINDOW STATE TRANSITIONS ----------

  function applyUiState(next, syncBackend = true) {
    state.ui = next;
    document.body.dataset.state = next;
    save();
    if (syncBackend && invoke) {
      invoke('set_ui_state', { state: next }).catch((e) => console.warn(e));
    }
    if (next === 'panel') {
      collapseHoldUntil = Date.now() + 400;
      showTab(state.tab);
      startPolling();
    } else if (next === 'collapsed') {
      startPolling();
    } else {
      stopPolling();
    }
  }

  function expandPanel() {
    if (state.ui === 'panel') return;
    applyUiState('panel', true);
  }

  function collapsePanel() {
    if (state.ui === 'collapsed') return;
    applyUiState('collapsed', true);
  }

  function hideToTray() {
    state.ui = 'hidden';
    document.body.dataset.state = 'hidden';
    stopPolling();
    if (invoke) invoke('hide_window').catch((e) => console.warn(e));
  }

  // ---------- BOOT & EVENTS ----------

  restoreTimer();

  dockEl.addEventListener('wheel', (e) => {
    if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
      dockEl.scrollLeft += e.deltaY;
      e.preventDefault();
    }
  }, { passive: false });

  for (const item of dockItems) {
    item.addEventListener('click', () => {
      if (item.dataset.action === 'hide') {
        hideToTray();
        return;
      }
      if (item.dataset.tab) showTab(item.dataset.tab);
    });
  }

  document.getElementById('btn-apps').addEventListener('click', () => {
    showTab(state.tab === 'apps' ? 'home' : 'apps');
  });
  document.getElementById('btn-search').addEventListener('click', () => {
    showTab(state.tab === 'search' ? 'home' : 'search');
  });
  document.getElementById('btn-status').addEventListener('click', () => {
    showTab('home');
    refreshLiveData();
  });
  document.getElementById('btn-quick-vol').addEventListener('click', () => {
    showTab('volume');
  });
  document.getElementById('btn-close').addEventListener('click', collapsePanel);

  // Pill drag vs click
  let dragOrigin = null;
  let dragActive = false;
  let suppressClick = false;

  pillEl.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    dragOrigin = { x: e.clientX, y: e.clientY };
    dragActive = false;
    suppressClick = false;
  });
  window.addEventListener('pointermove', (e) => {
    if (!dragOrigin || dragActive) return;
    if (Math.hypot(e.clientX - dragOrigin.x, e.clientY - dragOrigin.y) < 4) return;
    dragActive = true;
    suppressClick = true;
    if (invoke) invoke('start_drag').catch(() => {});
  });
  window.addEventListener('pointerup', () => { dragOrigin = null; dragActive = false; });
  window.addEventListener('pointercancel', () => { dragOrigin = null; dragActive = false; });
  pillEl.addEventListener('click', () => {
    if (suppressClick) { suppressClick = false; return; }
    expandPanel();
  });
  pillEl.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      expandPanel();
    }
  });

  document.addEventListener('keydown', (e) => {
    if (state.ui !== 'panel') return;
    if (e.key === 'Escape') {
      e.preventDefault();
      collapsePanel();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      showTab('search');
      return;
    }
    if (state.tab === 'calculator' && document.activeElement?.tagName !== 'INPUT') {
      const view = host.firstElementChild;
      if (view && view._calcPress) {
        if ('0123456789+-*/().%'.includes(e.key)) {
          e.preventDefault();
          view._calcPress(e.key);
        } else if (e.key === 'Enter' || e.key === '=') {
          e.preventDefault();
          view._calcPress('=');
        } else if (e.key === 'Backspace') {
          e.preventDefault();
          view._calcPress('back');
        }
      }
    }
  });

  window.addEventListener('blur', () => {
    if (!backendSettings.auto_collapse) return;
    if (Date.now() < collapseHoldUntil) return;
    const tag = document.activeElement?.tagName;
    if (tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA') return;
    if (state.ui === 'panel') collapsePanel();
  });

  if (tauriEvent && typeof tauriEvent.listen === 'function') {
    tauriEvent.listen('mello-state-changed', (ev) => {
      const next = ev?.payload;
      if (next === 'panel' || next === 'collapsed' || next === 'hidden') {
        if (next !== state.ui) applyUiState(next, false);
      }
    });
    tauriEvent.listen('mello-calendar-reminder', (ev) => {
      const item = ev?.payload;
      if (item && item.title) {
        showToast('Reminder: ' + item.title + ' (' + item.time + ')');
        if (state.ui === 'panel' && state.tab === 'calendar') {
          showTab('calendar');
        }
      }
    });
  }

  if (state.timer.running && !document.hidden) startTimerTicks();

  if (invoke) {
    invoke('ui_ready')
      .then(() => Promise.all([invoke('get_ui_state'), invoke('get_settings')]))
      .then(([backendState, settings]) => {
        if (settings) backendSettings = settings;
        applyTheme(backendSettings.theme, backendSettings.accent_color);
        if (backendState === 'panel' || backendState === 'collapsed' || backendState === 'hidden') {
          state.ui = backendState;
          document.body.dataset.state = backendState;
        }
        document.body.dataset.ready = '1';
        if (state.ui === 'panel') showTab(state.tab);
        updatePill();
        startPolling();
      })
      .catch(() => {
        document.body.dataset.ready = '1';
        showTab(state.tab);
        updatePill();
      });
  } else {
    applyTheme(backendSettings.theme, backendSettings.accent_color);
    document.body.dataset.ready = '1';
    state.ui = 'panel';
    document.body.dataset.state = 'panel';
    showTab(state.tab);
    updatePill();
  }
})();
