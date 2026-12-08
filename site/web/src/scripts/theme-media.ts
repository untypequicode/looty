// @ts-nocheck : inséré tel quel dans la page (Base.astro, `?raw`), donc du JavaScript simple.
// Captures et clips dans le thème du visiteur. Le balisage par défaut est Nocturne ; quand le thème change (attribut
// data-look de <html>, posé par le menu « Thème » et au chargement), on réécrit les éléments marqués :
//   data-media-dir  : « shots » ou « clips » (dossier de public/)
//   data-media-name : nom de base (board, phone-home…)
//   data-media-mode : « light » ou « dark »
//   data-media-lang : « fr » ou « en »
//   data-media-look : (facultatif) thème imposé, sans suivre le visiteur (pages /themes/<id>/)
// Fichiers : /<dir>/<name>-[<thème>-]<mode>-<lang>.{webp,webm}, sans préfixe pour Nocturne ; la variante -900 sert au srcset.
// <img> : src et srcset (si présent). <video> : src de chaque <source> et poster. Rien n'est téléchargé tant que le thème reste Nocturne.
(function () {
  var root = document.documentElement;
  function path(el, look) {
    var d = el.dataset, own = d.mediaLook || look;
    return '/' + d.mediaDir + '/' + d.mediaName + '-' + (own === 'nocturne' ? '' : own + '-') + d.mediaMode + '-' + d.mediaLang;
  }
  function apply() {
    var look = root.dataset.look || 'nocturne';
    var els = document.querySelectorAll('[data-media-name]');
    for (var i = 0; i < els.length; i++) {
      var el = els[i], p = path(el, look);
      if (el.tagName === 'IMG') {
        if (el.getAttribute('src') !== p + '.webp') el.setAttribute('src', p + '.webp');
        if (el.hasAttribute('srcset')) {
          var set = p + '-900.webp 900w, ' + p + '.webp 1800w';
          if (el.getAttribute('srcset') !== set) el.setAttribute('srcset', set);
        }
      } else if (el.tagName === 'VIDEO') {
        var changed = false, srcs = el.querySelectorAll('source');
        for (var j = 0; j < srcs.length; j++) {
          if (srcs[j].getAttribute('src') !== p + '.webm') { srcs[j].setAttribute('src', p + '.webm'); changed = true; }
        }
        if (el.getAttribute('poster') !== p + '.webp') el.setAttribute('poster', p + '.webp');
        if (changed) el.load();
      }
    }
  }
  new MutationObserver(apply).observe(root, { attributes: true, attributeFilter: ['data-look'] });
  apply();
})();
