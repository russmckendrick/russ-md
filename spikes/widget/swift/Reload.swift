// The app's half in Swift: WidgetCenter has no Objective-C face, so Rust cannot call it itself.
import WidgetKit

@_silgen_name("spike_said")
func said(_ what: UnsafePointer<CChar>)

@_cdecl("spike_reload_widgets")
public func reloadWidgets() {
    WidgetCenter.shared.reloadAllTimelines()
}

/// Says which of the app's widgets the user has put somewhere.
@_cdecl("spike_list_widgets")
public func listWidgets() {
    WidgetCenter.shared.getCurrentConfigurations { found in
        let words = switch found {
        case .success(let widgets): "widgets in use: \(widgets.map { "\($0.kind) \($0.family)" })"
        case .failure(let why): "widgets in use could not be asked for: \(why)"
        }
        words.withCString { said($0) }
    }
}
