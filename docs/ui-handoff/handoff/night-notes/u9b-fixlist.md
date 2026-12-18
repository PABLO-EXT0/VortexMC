Ready-to-apply fixes for night-u9b (from the blocked Haiku agent, read against mockup-audit.md):
1. common.slint SettingRow: height 86 to 80, label y 31 to 28, control y 21 to 18, toggle y 31 to 28, divider y 85 to 79, Stepper y 21 to 18.
2. launcher.slint: row pitch 86 to 80; Discord dropdown row y 450 to 420; menu width 279 to 212, y about 466.
3. downloads.slint: pitch 62 to 80 (y 88, 168); menu width 212; hint y recalculated under the rows.
4. storage.slint: pitch 86 to 80 (y 130, 210, 290, 370, 450, 530).
5. security.slint: pitch 100 to 80 (y 148 ... 468).
6. about.slint: pitch 95 to 80 (y 213, 293, 373, 453).
7. audit.slint: pitch 78 to 80; dropdown width 350, right-aligned, right edge 1410.
8. usage.slint: legend pitch 71 to 80; Open data folder width 212, right edge 1410.
9. java.slint: SettingRow pitch 86 to 80; move dependent y values.
10. Root title: the Usage page title is "Storage", the Audit log page title is "Security & privacy" (sub-headings stay).
11. lib.rs: trash.keep_days and world_trash.keep_days both clamp to 1..=90.
12. lib.rs Usage fixture: category sizes in bytes (x1e9), totalling 72.4 GB.
