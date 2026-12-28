import QtQuick

/*
  Spotlight-style search surface. It searches installed applications, recent
  files, settings panes and, when enabled, web suggestions.

  Indexing is performed by rigel-search outside this process; the component
  debounces keystrokes and asks the backend for results rather than walking the
  filesystem itself.
*/
Item {
    id: root

    property string query: ""
    property int selectedIndex: 0
    property var results: []
    property bool searching: false

    signal queryChanged(string text)
    signal resultActivated(var result)
    signal dismissed()

    implicitWidth: 560
    implicitHeight: panel.height

    Rectangle {
        id: panel
        width: parent.width
        height: listColumn.height + searchRow.height + Theme.spaceLg * 2 + Theme.spaceSm
        radius: Theme.radiusPanel
        color: Qt.rgba(0.086, 0.09, 0.14, 0.97)
        border.width: 1
        border.color: Qt.rgba(1, 1, 1, 0.10)

        // The search field sits above the results with a soft divider.
        Row {
            id: searchRow
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.margins: Theme.spaceLg
            spacing: Theme.spaceMd

            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: "\u2315"
                color: Theme.textTertiary
                font.pixelSize: 18
            }

            TextInput {
                id: input
                width: parent.width - 50
                anchors.verticalCenter: parent.verticalCenter
                color: Theme.textPrimary
                font.family: Theme.fontUi
                font.pixelSize: 19
                selectionColor: Theme.accent
                selectedTextColor: Theme.onAccent
                focus: true
                text: root.query
                clip: true
                onTextChanged: {
                    root.query = text
                    root.selectedIndex = 0
                    debounce.restart()
                }
                Keys.onDownPressed: root.selectedIndex =
                    Math.min(root.selectedIndex + 1, Math.max(0, root.results.length - 1))
                Keys.onUpPressed: root.selectedIndex = Math.max(root.selectedIndex - 1, 0)
                Keys.onReturnPressed: {
                    if (root.results.length > 0) {
                        root.resultActivated(root.results[root.selectedIndex])
                    }
                }
                Keys.onEscapePressed: root.dismissed()

                Text {
                    visible: input.text.length === 0
                    text: "Search applications, files and settings"
                    color: Theme.textTertiary
                    font: input.font
                }
            }

            Text {
                anchors.verticalCenter: parent.verticalCenter
                visible: root.searching
                text: "\u2026"
                color: Theme.lavender
                font.pixelSize: 16
            }
        }

        Timer {
            id: debounce
            interval: 120
            onTriggered: root.queryChanged(root.query)
        }

        Rectangle {
            id: divider
            anchors.top: searchRow.bottom
            anchors.topMargin: Theme.spaceMd
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: Theme.spaceLg
            anchors.rightMargin: Theme.spaceLg
            height: 1
            color: Theme.borderSubtle
            visible: root.results.length > 0
        }

        Column {
            id: listColumn
            anchors.top: divider.bottom
            anchors.topMargin: Theme.spaceSm
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: Theme.spaceSm
            anchors.rightMargin: Theme.spaceSm

            Repeater {
                model: root.results
                delegate: Rectangle {
                    id: row
                    required property var modelData
                    required property int index
                    width: listColumn.width
                    height: 38
                    radius: Theme.radiusControl
                    color: index === root.selectedIndex ? Theme.surfaceOverlay : "transparent"

                    Row {
                        anchors.left: parent.left
                        anchors.leftMargin: Theme.spaceMd
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: Theme.spaceMd

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: row.modelData.glyph || "\u25A1"
                            color: Theme.lavender
                            font.pixelSize: 12
                            width: 16
                        }

                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 0
                            Text {
                                text: row.modelData.title
                                color: Theme.textPrimary
                                font.family: Theme.fontUi
                                font.pixelSize: Theme.fontBody
                            }
                            Text {
                                visible: !!row.modelData.subtitle
                                text: row.modelData.subtitle || ""
                                color: Theme.textTertiary
                                font.family: Theme.fontUi
                                font.pixelSize: Theme.fontCaption
                            }
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: {
                            root.selectedIndex = row.index
                            root.resultActivated(row.modelData)
                        }
                    }
                }
            }
        }
    }
}
