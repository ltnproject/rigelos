import QtQuick
import QtQuick.Window
import "."

/*
  Development harness for the Rigel shell surfaces.

  This is not the shipped shell: the real shell process is a C++/Rust host that
  drives these surfaces from compositor and platform-service state. Running this
  file with qmlscene or qml gives a static preview of the layout for design work.

      qml desktop/shell/qml/Main.qml
*/
Window {
    id: window
    width: 1440
    height: 900
    visible: true
    title: "Rigel Shell preview"
    color: Theme.background

    property bool showMissionControl: false
    property bool showSpotlight: false

    Desktop {
        anchors.fill: parent
    }

    MenuBar {
        id: menuBar
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        onControlCenterRequested: controlCenter.visible = !controlCenter.visible
        onSpotlightRequested: window.showSpotlight = !window.showSpotlight
    }

    ControlCenter {
        id: controlCenter
        visible: false
        anchors.top: menuBar.bottom
        anchors.right: parent.right
        anchors.topMargin: Theme.spaceXs
        anchors.rightMargin: Theme.spaceSm
    }

    Dock {
        id: dock
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Theme.spaceSm
    }

    MissionControl {
        anchors.fill: parent
        visible: window.showMissionControl
        windows: [
            { id: 1, title: "Files \u2014 Projects", glyph: "\u25A4" },
            { id: 2, title: "Terminal \u2014 rigel-build", glyph: ">_" },
            { id: 3, title: "Code \u2014 compositor.rs", glyph: "{ }" }
        ]
    }

    Spotlight {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.top
        anchors.topMargin: 140
        visible: window.showSpotlight
        results: [
            { title: "Rigel Files", subtitle: "Application", glyph: "\u25A4" },
            { title: "Display settings", subtitle: "Settings", glyph: "\u2699" },
            { title: "rigel.toml", subtitle: "Recent file", glyph: "\u25A1" }
        ]
        onDismissed: window.showSpotlight = false
    }

    Shortcut {
        sequence: "Ctrl+Space"
        onActivated: window.showSpotlight = !window.showSpotlight
    }

    Shortcut {
        sequence: "Ctrl+Up"
        onActivated: window.showMissionControl = !window.showMissionControl
    }
}
