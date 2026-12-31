// The look before the first paint: defaults of Toolwerk UI, on top the
// choice of this browser.
(function () {
  'use strict';
  var root = document.documentElement;
  var defaults = { style: 'werk', nav: 'doppel', tone: 'zwei', controls: 'verbunden', glow: 'aus', btn3d: 'an', sel3d: 'an',
    crumbs: 'pfeile', corners: 'weich', space: 'luftig', fields: 'bisher', weight: 'mittel', text: 'mittel' };
  var key = 'pinboard.look';
  var system = matchMedia('(prefers-color-scheme: dark)');
  function read() {
    try { return JSON.parse(localStorage.getItem(key)) || {}; } catch (e) { return {}; }
  }
  function apply() {
    var look = read();
    Object.keys(defaults).forEach(function (k) { root.dataset[k] = defaults[k]; });
    if (look.style === 'buero') root.dataset.style = 'buero';
    var dark = look.theme === 'dark' || (look.theme !== 'light' && system.matches);
    root.dataset.theme = dark ? 'admin-dark' : 'admin';
    root.dataset.accent = look.accent || 'blau';
    root.dataset.surface = look.surface || 'neutral';
    root.dataset.pattern = look.pattern || 'punkte';
    root.dataset.tilt = look.tilt === false ? 'aus' : 'an';
  }
  apply();
  system.addEventListener('change', apply);
  addEventListener('storage', apply);
  window.pinboardLook = {
    get: read,
    set: function (change) {
      var look = Object.assign(read(), change);
      try { localStorage.setItem(key, JSON.stringify(look)); } catch (e) { /* the choice lasts for this page */ }
      apply();
    },
  };
})();
