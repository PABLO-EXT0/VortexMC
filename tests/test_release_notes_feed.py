"""The Home changelog card's notes from the GitHub Releases feed: parsing, caching, failure, the settings gate and safety.
All network is a MockTransport; nothing leaves the machine."""
import json
from xml.sax.saxutils import escape

import httpx
import pytest

from vortexmc.services.release_notes import FRESH, MAX_ITEM_CHARS, RETRY, ReleaseNotes, notes_from_html, parse_feed
from vortexmc.services.update_fetch import Fetcher

REPO = "pablo/vortexmc-releases"
BODY_108 = ("<h3>Added</h3><ul><li>Eleven more <strong>app layouts</strong> in Settings &gt; Layout, see "
            "<a href=\"https://example.org/x\">the guide</a>.</li></ul>"
            "<h3>Fixed</h3><ul><li>Top tabs work.<ul><li>Even nested ones.</li></ul></li><li>The card <code>reads</code> GitHub.</li></ul>"
            "<p><strong>Full Changelog</strong>: v1.0.7...v1.0.8</p>")
BODY_107 = "<h3>Added</h3><ul><li>Disk usage in Settings.</li></ul>"


def entry(tag, body, day="2026-11-11"):
    return (f"<entry><id>tag:github.com,2008:Repository/1/{tag}</id><updated>{day}T10:00:00Z</updated>"
            f"<link rel=\"alternate\" type=\"text/html\" href=\"https://github.com/{REPO}/releases/tag/{tag}\"/>"
            f"<title>VortexMC {tag}</title><content type=\"html\">{escape(body)}</content></entry>")


def feed(*entries):
    return ('<?xml version="1.0" encoding="UTF-8"?><feed xmlns="http://www.w3.org/2005/Atom"><title>Releases</title>'
            + "".join(entries) + "</feed>").encode()


FEED = feed(entry("v1.0.8", BODY_108), entry("v1.0.7", BODY_107, "2026-11-08"))


class Clock:
    def __init__(self):
        self.t = 1_000_000.0

    def __call__(self):
        return self.t


class Site:
    """Stands in for github.com: serves the feed (or a failure) and counts the requests."""

    def __init__(self, body=FEED, status=200, location=None):
        self.body, self.status, self.location, self.hits = body, status, location, []

    def __call__(self, request):
        self.hits.append(str(request.url))
        if self.location:
            return httpx.Response(302, headers={"location": self.location})
        return httpx.Response(self.status, content=self.body if self.status == 200 else b"")


def notes(tmp_path, site, *, enabled=True, repo=REPO, clock=None):
    return ReleaseNotes(tmp_path, enabled=lambda: enabled, identity=lambda: (repo, "key"),
                        fetcher=Fetcher(transport=httpx.MockTransport(site)), now=clock or Clock())


def test_parse_reads_sections_dates_and_plain_text():
    found = parse_feed(FEED)
    assert set(found) == {"1.0.8", "1.0.7"}
    got = found["1.0.8"]
    assert got["date"] == "2026-11-11" and got["source"] == "github"
    assert got["sections"][0] == {"title": "Added", "items": ["Eleven more app layouts in Settings > Layout, see the guide."]}
    assert got["sections"][1]["title"] == "Fixed"
    assert sorted(got["sections"][1]["items"]) == ["Even nested ones.", "The card reads GitHub.", "Top tabs work."]
    flat = [i for s in got["sections"] for i in s["items"]]
    assert all("<" not in i and "http" not in i for i in flat)          # markup and links are gone: text only
    assert not any("Full Changelog" in i for i in flat)                 # a paragraph after a list is not a note


def test_html_is_cut_down_to_text():
    out = notes_from_html("<h3>Added</h3><ul><li>one<script>alert(1)</script> <img src=x onerror=alert(2)></li></ul>")
    assert out == [{"title": "Added", "items": ["one"]}]


def test_limits_and_paragraph_fallback():
    long = notes_from_html("<ul><li>" + "x" * 5000 + "</li></ul>")
    assert len(long[0]["items"][0]) == MAX_ITEM_CHARS and long[0]["items"][0].endswith("\u2026")
    many = notes_from_html("<ul>" + "<li>n</li>" * 100 + "</ul>")
    assert sum(len(s["items"]) for s in many) <= 20
    assert notes_from_html("<p>Just a sentence.</p><p>Another.</p>") == [{"title": "", "items": ["Just a sentence.", "Another."]}]
    assert notes_from_html("") == [] and notes_from_html("<h3>Added</h3>") == []


@pytest.mark.parametrize("bad", [b"<!DOCTYPE feed [<!ENTITY a 'b'>]><feed/>", b"not xml at all", b"x" * (600 * 1024)])
def test_a_hostile_or_broken_feed_is_refused(bad):
    with pytest.raises(ValueError):
        parse_feed(bad)


def test_releases_without_a_version_tag_or_notes_are_skipped():
    odd = feed(entry("nightly", BODY_108), entry("v1.0.9", "<p></p>"), entry("v1.0.8", BODY_108))
    assert list(parse_feed(odd)) == ["1.0.8"]


def test_gets_the_notes_for_exactly_that_version(tmp_path):
    site = Site()
    n = notes(tmp_path, site)
    assert n.get("1.0.8")["sections"][0]["title"] == "Added"
    assert n.get("1.0.7")["date"] == "2026-11-08"
    assert n.get("1.0.10") is None and n.get("0.1.0-mock") is None and n.get("junk") is None   # never a prefix or nearest match
    assert site.hits == [f"https://github.com/{REPO}/releases.atom"]                           # one request served all of them


def test_a_good_answer_is_reused_then_refreshed(tmp_path):
    site, clock = Site(), Clock()
    n = notes(tmp_path, site, clock=clock)
    n.get("1.0.8")
    clock.t += FRESH - 1
    n.get("1.0.8")
    assert len(site.hits) == 1
    clock.t += 2
    n.get("1.0.8")
    assert len(site.hits) == 2
    assert notes(tmp_path, site, clock=clock).get("1.0.8") and len(site.hits) == 2   # a new run reads the saved copy


def test_failure_keeps_the_last_notes_and_retries_later(tmp_path):
    site, clock = Site(), Clock()
    n = notes(tmp_path, site, clock=clock)
    assert n.get("1.0.8")
    site.status = 503
    clock.t += FRESH + 1
    assert n.get("1.0.8") is not None and len(site.hits) == 2            # refresh failed, the saved notes still serve
    n.get("1.0.8")
    assert len(site.hits) == 2                                           # and it does not hammer the server
    clock.t += RETRY + 1
    site.status, site.body = 200, feed(entry("v1.0.8", BODY_107))
    assert n.get("1.0.8")["sections"][0]["items"] == ["Disk usage in Settings."] and len(site.hits) == 3


def test_offline_or_no_release_yet_is_none_not_an_error(tmp_path):
    assert notes(tmp_path, Site(status=404)).get("1.0.8") is None

    def refuse(request):
        raise httpx.ConnectError("offline")
    n = ReleaseNotes(tmp_path, identity=lambda: (REPO, "k"), fetcher=Fetcher(transport=httpx.MockTransport(refuse)))
    assert n.get("1.0.8") is None


def test_switched_off_or_unconfigured_makes_no_request(tmp_path):
    site = Site()
    assert notes(tmp_path, site, enabled=False).get("1.0.8") is None
    assert notes(tmp_path, site, repo="").get("1.0.8") is None
    assert notes(tmp_path, site, repo="not a repo").get("1.0.8") is None
    assert site.hits == []


def test_only_allowed_hosts_are_followed(tmp_path):
    site = Site(location="https://evil.example/releases.atom")
    assert notes(tmp_path, site).get("1.0.8") is None
    assert site.hits == [f"https://github.com/{REPO}/releases.atom"]


def test_a_saved_copy_for_another_repo_or_a_damaged_file_is_not_trusted(tmp_path):
    site = Site()
    notes(tmp_path, site).get("1.0.8")
    notes(tmp_path, site, repo="someone/else").get("1.0.8")
    assert len(site.hits) == 2                                           # the other repo's cache is not reused
    (tmp_path / "release_notes.json").write_text("{not json", encoding="utf-8")
    assert notes(tmp_path, site).get("1.0.8") and len(site.hits) == 3
    (tmp_path / "release_notes.json").write_text(json.dumps({"repo": "someone/else", "fetched_at": "x", "entries": []}), encoding="utf-8")
    assert notes(tmp_path, site).get("1.0.8") and len(site.hits) == 4
