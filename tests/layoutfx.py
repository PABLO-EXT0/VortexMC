"""Home structure snapshots for the layout tests: the region tree of Home (tag, classes, label), a few levels deep,
with no text and no state classes, so a refactor of the layout engine can prove it kept every layout's DOM."""
import json

WALK = """(depth) => {
  const skip = /^(is-|in-|mi-|skeleton|flip)/;
  const walk = (el, d) => {
    const node = { tag: el.tagName.toLowerCase(), cls: [...el.classList].filter((c) => !skip.test(c)).sort() };
    const label = el.getAttribute('aria-label');
    if (label) node.label = true;
    if (d < depth) { const kids = [...el.children].filter((k) => !k.hidden && k.tagName !== 'SCRIPT').map((k) => walk(k, d + 1)); if (kids.length) node.kids = kids; }
    return node;
  };
  return [...document.querySelector('.page').children].filter((k) => k.childElementCount || k.className).map((k) => walk(k, 1));
}"""


def home_structure(browser, base, layout, depth=3, width=1280, height=820):
    ctx = browser.new_context(viewport={"width": width, "height": height})
    page = ctx.new_page()
    page.goto(f"{base}/?mock=1&seed=1&servers=seed&skin=0&layout={layout}#/")
    page.wait_for_selector(".page", timeout=10000)
    page.wait_for_timeout(1200)
    tree = page.evaluate(WALK, depth)
    page.evaluate("document.querySelectorAll('.page > div:not([class])').forEach((e) => { if (!e.childElementCount) e.remove(); })")
    ctx.close()
    return tree


def dump(tree):
    return json.dumps(tree, indent=1, sort_keys=True)
