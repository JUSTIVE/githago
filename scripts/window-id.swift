// Prints the CGWindowID of githago's main window (the largest), for
// `screencapture -l`. Usage: swift scripts/window-id.swift
import CoreGraphics
let list = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as? [[String: Any]] ?? []
var best: (Int, Double) = (0, 0)
for w in list where (w["kCGWindowOwnerName"] as? String) == "githago" && (w["kCGWindowLayer"] as? Int) == 0 {
    let b = w["kCGWindowBounds"] as? [String: Any] ?? [:]
    let area = ((b["Width"] as? Double) ?? 0) * ((b["Height"] as? Double) ?? 0)
    if area > best.1, let id = w["kCGWindowNumber"] as? Int { best = (id, area) }
}
if best.0 != 0 { print(best.0) }
