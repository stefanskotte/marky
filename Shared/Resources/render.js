// Marky renderer. Runs inside JavaScriptCore (no DOM), both in the app and in
// the Quick Look extension. Depends on markdown-it, markdown-it-footnote and
// highlight.js having been evaluated first. Entry point: markyRender(src, opts)
// → JSON string { html, headings: [{level, text, id}], title }.
(function () {
  "use strict";
  var g = globalThis;

  function escapeHtml(s) {
    return String(s)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  // GitHub-style heading slugs.
  function slugify(s) {
    return s
      .trim()
      .toLowerCase()
      .replace(/[^\p{L}\p{N}\s_-]/gu, "")
      .replace(/\s/g, "-");
  }

  function headingText(inline) {
    if (!inline || !inline.children) return "";
    return inline.children
      .filter(function (t) { return t.type === "text" || t.type === "code_inline"; })
      .map(function (t) { return t.content; })
      .join("");
  }

  // Heading ids + outline.
  function anchorsPlugin(md) {
    md.core.ruler.push("marky_anchors", function (state) {
      var toks = state.tokens, used = {}, heads = [];
      for (var i = 0; i < toks.length; i++) {
        if (toks[i].type !== "heading_open") continue;
        var text = headingText(toks[i + 1]);
        var base = slugify(text) || "section", slug = base, n = 1;
        while (used[slug]) slug = base + "-" + n++;
        used[slug] = true;
        toks[i].attrSet("id", slug);
        heads.push({ level: +toks[i].tag.slice(1), text: text, id: slug });
      }
      state.env.headings = heads;
    });
  }

  // GitHub task lists: "- [ ] todo" / "- [x] done".
  function taskListPlugin(md) {
    md.core.ruler.push("marky_tasks", function (state) {
      var toks = state.tokens;
      for (var i = 2; i < toks.length; i++) {
        var t = toks[i];
        if (t.type !== "inline") continue;
        if (toks[i - 1].type !== "paragraph_open" || toks[i - 2].type !== "list_item_open") continue;
        var m = /^\[([ xX])\][ \t]+/.exec(t.content);
        if (!m) continue;
        var first = t.children[0];
        if (!first || first.type !== "text" || first.content.indexOf(m[0]) !== 0) continue;
        first.content = first.content.slice(m[0].length);
        var cb = new state.Token("html_inline", "", 0);
        cb.content = '<input type="checkbox" class="task-list-item-checkbox" disabled' +
          (m[1] === " " ? "" : " checked") + "> ";
        t.children.unshift(cb);
        toks[i - 2].attrJoin("class", "task-list-item");
        for (var j = i - 3; j >= 0; j--) {
          var tj = toks[j];
          if ((tj.type === "bullet_list_open" || tj.type === "ordered_list_open") &&
              tj.level === toks[i - 2].level - 1) {
            if ((tj.attrGet("class") || "").indexOf("contains-task-list") < 0) {
              tj.attrJoin("class", "contains-task-list");
            }
            break;
          }
        }
      }
    });
  }

  // GitHub alerts: "> [!NOTE]", TIP, IMPORTANT, WARNING, CAUTION.
  function alertsPlugin(md) {
    var titles = { note: "Note", tip: "Tip", important: "Important", warning: "Warning", caution: "Caution" };
    md.core.ruler.push("marky_alerts", function (state) {
      var toks = state.tokens;
      for (var i = 0; i < toks.length - 2; i++) {
        if (toks[i].type !== "blockquote_open" || toks[i + 1].type !== "paragraph_open") continue;
        var inline = toks[i + 2];
        var m = /^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]/i.exec(inline.content);
        if (!m) continue;
        var kind = m[1].toLowerCase();
        toks[i].attrJoin("class", "markdown-alert markdown-alert-" + kind);
        var ch = inline.children;
        if (ch.length && ch[0].type === "text") {
          ch[0].content = ch[0].content.replace(/^\[!\w+\][ \t]*/, "");
          if (!ch[0].content) {
            ch.shift();
            if (ch.length && (ch[0].type === "softbreak" || ch[0].type === "hardbreak")) ch.shift();
          }
        }
        var title = new state.Token("html_inline", "", 0);
        title.content = '<span class="markdown-alert-title">' + titles[kind] + "</span>";
        ch.unshift(title);
      }
    });
  }

  // :shortcode: emoji as on GitHub. markdown-it-emoji's own rule matches text against one regex of
  // ~1,900 alternatives, which JavaScriptCore runs ~40x slower than the rest of the render put
  // together; looking each :word: up in its table gives the same result. Its table is read by
  // running its loader against a stand-in that stops at the first assign() (the merged options).
  var emojiDefs = (function () {
    if (!g.markdownitEmoji) return null;
    var defs = null;
    try {
      g.markdownitEmoji({ utils: { assign: function (a, b) { defs = b && b.defs; throw 0; } } });
    } catch (e) { /* expected */ }
    return defs && typeof defs === "object" ? defs : null;
  })();

  function emojiPlugin(md) {
    var has = Object.prototype.hasOwnProperty;
    var code = /:([a-z0-9_+-]+):/gi;
    md.renderer.rules.emoji = function (toks, i) { return toks[i].content; };
    md.core.ruler.after("linkify", "marky_emoji", function (state) {
      var blocks = state.tokens;
      for (var b = 0; b < blocks.length; b++) {
        if (blocks[b].type !== "inline") continue;
        var ch = blocks[b].children, autolink = 0;
        for (var i = ch.length - 1; i >= 0; i--) {
          var t = ch[i];
          // Walking backwards: link_close comes first. Leave autolinked URLs alone.
          if (t.type === "link_close" && t.info === "auto") autolink++;
          if (t.type === "link_open" && t.info === "auto") autolink--;
          if (t.type !== "text" || autolink > 0 || t.content.indexOf(":") < 0) continue;
          var text = t.content, out = [], last = 0, m;
          code.lastIndex = 0;
          while ((m = code.exec(text))) {
            if (!has.call(emojiDefs, m[1])) { code.lastIndex = m.index + 1; continue; }
            if (m.index > last) {
              var before = new state.Token("text", "", 0);
              before.content = text.slice(last, m.index);
              out.push(before);
            }
            var e = new state.Token("emoji", "", 0);
            e.markup = m[1];
            e.content = emojiDefs[m[1]];
            out.push(e);
            last = code.lastIndex;
          }
          if (!out.length) continue;
          if (last < text.length) {
            var after = new state.Token("text", "", 0);
            after.content = text.slice(last);
            out.push(after);
          }
          ch.splice.apply(ch, [i, 1].concat(out));
        }
      }
    });
  }

  // ```wavedrom fences → WaveDrom diagrams (timing, register bit fields, logic). wavedrom.min.js
  // is loaded by the app only for documents that contain one, so it may be missing here. Each
  // diagram becomes a self-contained SVG image: WaveDrom's own <style> can't reach the page, and
  // the page still runs no script. A block WaveDrom can't read stays code, with the reason.
  var waveIndex = 0;

  // A wavedrom fence to draw: not one that sits in a "Show code" section, as Export for GitHub
  // writes under each image (that one is the diagram's source and stays code).
  function isWaveDrom(toks, i) {
    var lang = (toks[i].info || "").trim().split(/\s+/)[0].toLowerCase();
    if (lang !== "wavedrom") return false;
    var prev = toks[i - 1];
    return !(prev && prev.type === "html_block" && /<summary>\s*Show code\s*<\/summary>\s*$/i.test(prev.content));
  }

  function waveDromPlugin(md) {
    var fence = md.renderer.rules.fence;
    md.renderer.rules.fence = function (toks, i, options, env, self) {
      if (!isWaveDrom(toks, i) || !g.markyWaveDrom) return fence(toks, i, options, env, self);
      try {
        var svg = g.markyWaveDrom(toks[i].content, waveIndex++);
        // Transparent instead of white, so the page shows through (and dark mode can invert it).
        svg = svg.replace(/style="stroke:none;fill:white"/g, 'style="stroke:none;fill:none"');
        var w = /<svg[^>]*\swidth="([\d.]+)"/.exec(svg), h = /<svg[^>]*\sheight="([\d.]+)"/.exec(svg);
        // The source under the diagram, folded away, highlighted as the JavaScript object it is.
        var info = toks[i].info;
        toks[i].info = "js";
        var code = fence(toks, i, options, env, self);
        toks[i].info = info;
        return '<div class="wavedrom"><img alt="WaveDrom diagram"' +
          (w ? ' width="' + w[1] + '"' : "") + (h ? ' height="' + h[1] + '"' : "") +
          ' src="data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg) + '"></div>\n' +
          '<details class="diagram-code"><summary>Show code</summary>\n' + code + "</details>\n";
      } catch (e) {
        return '<div class="diagram-error">WaveDrom: ' + escapeHtml(e && e.message || e) + "</div>\n" +
          fence(toks, i, options, env, self);
      }
    };
  }

  // ```mermaid fences → Mermaid diagrams. Mermaid needs a browser to lay out text, so the app draws
  // them in a hidden web view (Marky/MermaidRenderer.swift) and hands the SVGs back through
  // markyMermaidStore; until then (and always in Quick Look) a block shows as code, and its source
  // is listed in the render's mermaidPending.
  var mermaidStore = {}, mermaidStored = 0;
  var hasOwn = Object.prototype.hasOwnProperty;

  g.markyMermaidStore = function (results) {
    if (mermaidStored > 500) { mermaidStore = {}; mermaidStored = 0; }
    for (var src in results) {
      if (!hasOwn.call(results, src)) continue;
      if (!hasOwn.call(mermaidStore, src)) mermaidStored++;
      mermaidStore[src] = results[src];
    }
  };

  function mermaidPlugin(md) {
    var fence = md.renderer.rules.fence;
    md.renderer.rules.fence = function (toks, i, options, env, self) {
      var lang = (toks[i].info || "").trim().split(/\s+/)[0].toLowerCase();
      if (lang !== "mermaid") return fence(toks, i, options, env, self);
      var src = toks[i].content;
      var code = fence(toks, i, options, env, self);
      var done = hasOwn.call(mermaidStore, src) ? mermaidStore[src] : null;
      if (!done) {
        env.mermaidPending = env.mermaidPending || [];
        if (env.mermaidPending.indexOf(src) < 0) env.mermaidPending.push(src);
        return code;
      }
      if (!done.svg) {
        return '<div class="diagram-error">Mermaid: ' + escapeHtml(done.error || "unknown error") + "</div>\n" + code;
      }
      return '<div class="mermaid"><img alt="Mermaid diagram"' +
        (done.width ? ' width="' + escapeHtml(done.width) + '"' : "") +
        (done.height ? ' height="' + escapeHtml(done.height) + '"' : "") +
        ' src="data:image/svg+xml;charset=utf-8,' + encodeURIComponent(done.svg) + '"></div>\n' +
        '<details class="diagram-code"><summary>Show code</summary>\n' + code + "</details>\n";
    };
  }

  // YAML front matter → small collapsible metadata table.
  function splitFrontMatter(src) {
    var m = /^---[ \t]*\r?\n([\s\S]*?)\r?\n(---|\.\.\.)[ \t]*(\r?\n|$)/.exec(src);
    if (!m) return { body: src, html: "" };
    var rows = m[1].split(/\r?\n/).map(function (line) {
      var kv = /^([^:#\s][^:]*):\s*(.*)$/.exec(line);
      if (!kv) return "";
      return "<tr><th>" + escapeHtml(kv[1].trim()) + "</th><td>" +
        escapeHtml(kv[2].replace(/^["']|["']$/g, "")) + "</td></tr>";
    }).join("");
    var html = rows
      ? '<details class="front-matter"><summary>Front matter</summary><table>' + rows + "</table></details>\n"
      : "";
    return { body: src.slice(m[0].length), html: html };
  }

  var cache = {};

  function makeMd(opts) {
    var key = JSON.stringify(opts);
    if (cache[key]) return cache[key];
    var md = g.markdownit({
      html: true,
      linkify: true,
      typographer: !!opts.typographer,
      highlight: function (code, lang) {
        if (!opts.highlight || !lang || !g.hljs) return "";
        lang = lang.toLowerCase();
        if (!g.hljs.getLanguage(lang)) return "";
        try {
          return g.hljs.highlight(code, { language: lang, ignoreIllegals: true }).value;
        } catch (e) {
          return "";
        }
      },
    });
    if (g.markdownitFootnote) md.use(g.markdownitFootnote);
    // :smile: shortcodes as on GitHub; no :) style shortcuts (GitHub leaves those alone).
    if (emojiDefs) md.use(emojiPlugin);
    else if (g.markdownitEmoji) md.use(g.markdownitEmoji, { shortcuts: {} });
    md.use(taskListPlugin).use(alertsPlugin).use(anchorsPlugin).use(waveDromPlugin).use(mermaidPlugin);

    // Tables scroll horizontally instead of blowing out the layout.
    md.renderer.rules.table_open = function () { return '<div class="table-wrap"><table>\n'; };
    md.renderer.rules.table_close = function () { return "</table></div>\n"; };

    cache[key] = md;
    return md;
  }

  // For "Export for GitHub": every ```wavedrom block with its source lines (0-based, end exclusive,
  // counted in the whole file) and its SVG, or the reason it can't be drawn. The SVG gets a white
  // background so it stays readable in GitHub's dark mode.
  g.markyWaveDromBlocks = function (src) {
    src = String(src).replace(/^﻿/, "");
    var fm = splitFrontMatter(src);
    var offset = (src.slice(0, src.length - fm.body.length).match(/\n/g) || []).length;
    var md = makeMd({ highlight: false, typographer: false });
    var out = [];
    var toks = md.parse(fm.body, {});
    toks.forEach(function (t, i) {
      if (t.type !== "fence" || !t.map || !isWaveDrom(toks, i)) return;
      var block = { start: t.map[0] + offset, end: t.map[1] + offset };
      try {
        if (!g.markyWaveDrom) throw new Error("WaveDrom is not loaded");
        // Register and logic diagrams have no background of their own: give every image one.
        block.svg = g.markyWaveDrom(t.content, waveIndex++)
          .replace(/(<svg[^>]*>)/, '$1<rect width="100%" height="100%" fill="#fff"/>');
      } catch (e) {
        block.error = String(e && e.message || e);
      }
      out.push(block);
    });
    return JSON.stringify(out);
  };

  g.markyRender = function (src, opts) {
    opts = opts || {};
    var md = makeMd({ highlight: opts.highlight !== false, typographer: opts.typographer !== false });
    var fm = splitFrontMatter(String(src).replace(/^﻿/, ""));
    var env = {};
    var html = fm.html + md.render(fm.body, env);
    var headings = env.headings || [];
    var h1 = headings.filter(function (h) { return h.level === 1; })[0];
    return JSON.stringify({ html: html, headings: headings, title: h1 ? h1.text : null,
                           mermaidPending: env.mermaidPending || null });
  };
})();
