from vortexmc.services.logparse import LogParser


def run(*lines):
    p = LogParser()
    return [(x.level, x.text) for raw in lines for x in p.feed(raw + "\n")]


EVENT = ['<log4j:Event logger="dqo" timestamp="1" level="WARN" thread="Render thread">',
         '  <log4j:Message><![CDATA[Hello <world>]]></log4j:Message>', '</log4j:Event>']


def test_xml_event():
    assert run(*EVENT) == [("WARN", "[Render thread/WARN] Hello <world>")]


def test_multiline_message_and_throwable():
    out = run('<log4j:Event level="ERROR" thread="T">', '<log4j:Message><![CDATA[one', 'two]]></log4j:Message>',
              '<log4j:Throwable><![CDATA[java.lang.X', '\tat a.b]]></log4j:Throwable>', '</log4j:Event>')
    assert [t for _, t in out] == ["[T/ERROR] one", "two", "java.lang.X", "\tat a.b"]
    assert all(lv == "ERROR" for lv, _ in out)


def test_single_line_event():
    out = run('<log4j:Event level="INFO" thread="M"><log4j:Message><![CDATA[x]]></log4j:Message></log4j:Event>')
    assert out == [("INFO", "[M/INFO] x")]


def test_plain_lines_and_levels():
    assert run("plain", "") == [("INFO", "plain")]
    assert run("[12:00:00] [main/WARN]: hi")[0][0] == "WARN"
    assert run("Exception in thread \"main\" java.lang.Error")[0][0] == "ERROR"
    assert run("\tat a.b.C(D.java:1)")[0][0] == "ERROR"


def test_plain_between_events():
    assert [t for _, t in run("before", *EVENT, "after")] == ["before", "[Render thread/WARN] Hello <world>", "after"]
