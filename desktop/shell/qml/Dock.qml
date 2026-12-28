import QtQuick

/*
  The Rigel dock: a centred floating strip with pinned applications, running
  indicators and previews on hover.

  Drag and drop and previews need compositor cooperation through the
  rigel-shell-v1 protocol; this component renders the state it is given and
  emits intent. It never launches processes itself.
*/
Item {
    id: root

    property var applications: [
        { name: "Files", glyph: "\u25A4", pinned: true, running: true, badge: 0 },
        { name: "Terminal", glyph: ">_", pinned: true, running: true, badge: 0 },
        { name: "Code", glyph: "{ }", pinned: true, running: false, badge: 0 },
        { name: "Browser", glyph: "\u25CE", pinned: true, running: true, badge: 3 },
        { name: "Store", glyph: "\u25A3", pinned: false, running: false, badge: 0 }
    ]
    property bool autoHide: true
    property bool visibleByAutoHide: true

    signal applicationActivated(string name)
    signal previewRequested(string name, var anchor)

    implicitHeight: 64
    height: 64
    width: dockRow.width + Theme.spaceMd * 2

    opacity: autoHide && !visibleByAutoHide ? 0 : 1
    Behavior on opacity {
        NumberAnimation { duration: Theme.effectiveMotionNormal; easing.type: Easing.OutCubic }
    }

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusPanel
        color: Qt.rgba(0.082, 0.086, 0.13, 0.82)
        border.width: 1
        border.color: Qt.rgba(1, 1, 1, 0.08)

        // Clear space under the dock so it stays legible over bright wallpapers.
        Rectangle {
            anchors.fill: parent
            anchors.margins: -1
            radius: parent.radius
            color: "transparent"
            border.width: 1
            border.color: Qt.rgba(0, 0, 0, 0.35)
            z: -1
        }
    }

    Row {
        id: dockRow
        anchors.centerIn: parent
        spacing: Theme.spaceSm

        Repeater {
            model: root.applications
            delegate: Item {
                id: tile
                required property var modelData
                width: 46
                height: 46
                anchors.verticalCenter: parent.verticalCenter

                scale: tileMouse.containsMouse ? 1.12 : 1.0
                Behavior on scale {
                    NumberAnimation {
                        duration: Theme.reduceMotion ? 0 : Theme.motionFast
                        easing.type: Easing.OutBack
                    }
                }

                Rectangle {
                    id: iconBackground
                    anchors.fill: parent
                    radius: Theme.radiusControl
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Theme.accentHover }
                        GradientStop { position: 1.0; color: Theme.accent }
                    }
                    opacity: modelData.running ? 1.0 : 0.82
                }

                Text {
                    anchors.centerIn: iconBackground
                    text: modelData.glyph
                    color: Theme.onAccent
                    font.family: Theme.fontMono
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                }

                // Badge
                Rectangle {
                    visible: modelData.badge > 0
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.rightMargin: -3
                    anchors.topMargin: -3
                    width: 16
                    height: 16
                    radius: 8
                    color: Theme.danger

                    Text {
                        anchors.centerIn: parent
                        text: modelData.badge
                        color: "white"
                        font.family: Theme.fontUi
                        font.pixelSize: 9
                        font.weight: Font.Bold
                    }
                }

                // Running indicator
                Rectangle {
                    visible: modelData.running
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: -7
                    width: 4
                    height: 4
                    radius: 2
                    color: Theme.lavender
                }

                MouseArea {
                    id: tileMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: root.applicationActivated(modelData.name)
                    onPressAndHold: root.previewRequested(modelData.name, tile)
                }

                ToolTip {
                    visible: tileMouse.containsMouse
                    text: modelData.name
                    delay: 400
                }
            }
        }

        // Separator before the trash-like trailing slot.
        Rectangle {
            width: 1
            height: 30
            anchors.verticalCenter: parent.verticalCenter
            color: Qt.rgba(1, 1, 1, 0.10)
        }

        Item {
            width: 46
            height: 46
            anchors.verticalCenter: parent.verticalCenter

            Rectangle {
                anchors.fill: parent
                radius: Theme.radiusControl
                color: Theme.surfaceOverlay
            }

            Text {
                anchors.centerIn: parent
                text: "\u2699"
                color: Theme.textSecondary
                font.pixelSize: 17
            }
        }
    }
}
