import QtQuick

/*
  The desktop surface: wallpaper, desktop icons and the drag target for files.

  The wallpaper is the Rigel "Vega" default, a nebula over a lake chosen to match
  the indigo identity. Users can replace it; the shell keeps the last known good
  wallpaper if a file fails to load.
*/
Item {
    id: root

    property url wallpaperSource: Qt.resolvedUrl("../../../branding/wallpapers/rigel-vega.png")
    property color fallbackColor: Theme.background
    property bool wallpaperLoaded: wallpaperImage.status === Image.Ready
    property var desktopIcons: [
        { name: "Home", glyph: "\u2302" },
        { name: "Documents", glyph: "\u25A4" },
        { name: "Screenshots", glyph: "\u25A3" }
    ]

    Rectangle {
        anchors.fill: parent
        color: root.fallbackColor
    }

    Image {
        id: wallpaperImage
        anchors.fill: parent
        source: root.wallpaperSource
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        cache: true
        // A missing wallpaper must not flash white or leave a black hole.
        opacity: status === Image.Ready ? 1 : 0
        Behavior on opacity {
            NumberAnimation { duration: Theme.motionSlow }
        }
    }

    // Slight vertical scrim keeps menu bar text legible on bright skies.
    Rectangle {
        anchors.top: parent.top
        width: parent.width
        height: 80
        gradient: Gradient {
            GradientStop { position: 0.0; color: Qt.rgba(0, 0, 0, 0.28) }
            GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.0) }
        }
    }

    Column {
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.leftMargin: Theme.spaceXl
        anchors.topMargin: 56
        spacing: Theme.spaceXl

        Repeater {
            model: root.desktopIcons
            delegate: Item {
                required property var modelData
                width: 84
                height: 84

                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: 56
                    height: 56
                    radius: Theme.radiusControl
                    color: iconMouse.containsMouse
                           ? Qt.rgba(1, 1, 1, 0.14) : Qt.rgba(1, 1, 1, 0.06)
                    border.width: 1
                    border.color: Qt.rgba(1, 1, 1, 0.10)
                }

                Text {
                    anchors.centerIn: parent
                    anchors.verticalCenterOffset: -6
                    text: modelData.glyph
                    color: Theme.textPrimary
                    font.pixelSize: 24
                }

                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottom: parent.bottom
                    text: modelData.name
                    color: Theme.textPrimary
                    font.family: Theme.fontUi
                    font.pixelSize: Theme.fontSmall
                    style: Text.Outline
                    styleColor: Qt.rgba(0, 0, 0, 0.55)
                }

                MouseArea {
                    id: iconMouse
                    anchors.fill: parent
                    hoverEnabled: true
                }
            }
        }
    }
}
