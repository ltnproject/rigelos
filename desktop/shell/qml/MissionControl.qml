import QtQuick

/*
  Mission control: all windows on the current workspace laid out as previews,
  with the workspace strip along the top.

  Previews are buffer snapshots supplied by the compositor. This component does
  not render live window contents itself, which keeps the overview cheap even
  with many clients.
*/
Item {
    id: root

    property var windows: []
    property int workspaceCount: 4
    property int activeWorkspace: 0
    property var workspaceNames: ["Main", "Work", "Media", "Other"]

    signal windowActivated(int windowId)
    signal workspaceSelected(int index)

    implicitWidth: 1200
    implicitHeight: 700

    // Dim the desktop behind the overview.
    Rectangle {
        anchors.fill: parent
        color: Theme.scrim
    }

    Row {
        id: workspaceStrip
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.top
        anchors.topMargin: Theme.spaceXl
        spacing: Theme.spaceSm

        Repeater {
            model: root.workspaceCount
            delegate: Rectangle {
                id: chip
                required property int index
                width: Math.max(96, label.implicitWidth + Theme.spaceXl * 2)
                height: 30
                radius: 15
                color: index === root.activeWorkspace ? Theme.accent : Qt.rgba(1, 1, 1, 0.08)
                border.width: 1
                border.color: index === root.activeWorkspace
                              ? Theme.accentHover : Qt.rgba(1, 1, 1, 0.10)

                Text {
                    id: label
                    anchors.centerIn: parent
                    text: root.workspaceNames[index] || ("Workspace " + (index + 1))
                    color: index === root.activeWorkspace ? Theme.onAccent : Theme.textSecondary
                    font.family: Theme.fontUi
                    font.pixelSize: Theme.fontSmall
                    font.weight: index === root.activeWorkspace ? Font.DemiBold : Font.Normal
                }

                MouseArea {
                    anchors.fill: parent
                    onClicked: root.workspaceSelected(chip.index)
                }
            }
        }
    }

    Grid {
        id: previewGrid
        anchors.centerIn: parent
        anchors.verticalCenterOffset: 24
        columns: root.windows.length <= 3 ? Math.max(1, root.windows.length) : 3
        spacing: Theme.spaceLg

        Repeater {
            model: root.windows
            delegate: Rectangle {
                id: card
                required property var modelData
                width: 340
                height: 230
                radius: Theme.radiusWindow
                color: Theme.surface
                border.width: hover.containsMouse ? 2 : 1
                border.color: hover.containsMouse ? Theme.accent : Theme.borderSubtle
                scale: hover.containsMouse ? 1.02 : 1.0
                Behavior on scale {
                    NumberAnimation {
                        duration: Theme.reduceMotion ? 0 : Theme.motionFast
                        easing.type: Easing.OutCubic
                    }
                }

                // Placeholder for the compositor-provided buffer snapshot.
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 1
                    radius: parent.radius - 1
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Theme.surfaceRaised }
                        GradientStop { position: 1.0; color: Theme.surface }
                    }

                    Text {
                        anchors.centerIn: parent
                        text: modelData.title
                        color: Theme.textTertiary
                        font.family: Theme.fontUi
                        font.pixelSize: Theme.fontSmall
                        width: parent.width - Theme.spaceLg * 2
                        horizontalAlignment: Text.AlignHCenter
                        elide: Text.ElideRight
                    }
                }

                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: 34
                    radius: parent.radius
                    color: Qt.rgba(0, 0, 0, 0.35)

                    Row {
                        anchors.left: parent.left
                        anchors.leftMargin: Theme.spaceMd
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: Theme.spaceSm

                        Text {
                            text: modelData.glyph || "\u25A1"
                            color: Theme.lavender
                            font.pixelSize: 11
                        }
                        Text {
                            text: modelData.title
                            color: Theme.textPrimary
                            font.family: Theme.fontUi
                            font.pixelSize: Theme.fontSmall
                        }
                    }
                }

                MouseArea {
                    id: hover
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: root.windowActivated(modelData.id)
                }
            }
        }

        // Empty state keeps the surface understandable on a fresh workspace.
        Item {
            width: 340
            height: 230
            visible: root.windows.length === 0

            Text {
                anchors.centerIn: parent
                text: "No open windows"
                color: Theme.textTertiary
                font.family: Theme.fontUi
                font.pixelSize: Theme.fontBody
            }
        }
    }
}
