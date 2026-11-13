"""The Downloads button is its icon alone when idle, centred in its box in every layout (an empty count beside the icon used to push it off centre).
XMCL has its own Task Manager button and hides this one."""
import pytest

from prismfx import base, browser, open_page  # noqa: F401

OFFSET = """(() => { const b = document.querySelector('#task-pill .task-pill'), i = b.querySelector('.task-pill-icon svg'), r = b.getBoundingClientRect(), s = i.getBoundingClientRect();
  return [(s.left + s.right) / 2 - (r.left + r.right) / 2, (s.top + s.bottom) / 2 - (r.top + r.bottom) / 2]; })()"""


@pytest.mark.parametrize("layout", ["vortex", "prismlayout", "critlayout", "leatherlayout"])
def test_the_downloads_icon_is_centred_in_its_button(browser, base, layout):
    page, problems = open_page(browser, base, query=f"layout={layout}", width=1400, height=860)
    dx, dy = page.evaluate(OFFSET)
    assert abs(dx) <= 0.5 and abs(dy) <= 0.5, (layout, dx, dy)
    page.context.close()
    assert problems == []
