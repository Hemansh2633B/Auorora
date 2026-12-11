"""Native Qt raster widget. Driver sends a physical key and a compositor close."""
from PyQt5.QtCore import QT_VERSION_STR, Qt
from PyQt5.QtWidgets import QApplication, QLabel

app = QApplication([])
assert app.platformName().startswith('wayland')
class Window(QLabel):
    def keyPressEvent(self, event):
        if event.key() == Qt.Key_A:
            print('Qt received key', flush=True)
    def closeEvent(self,event):
        print('Qt received close',flush=True)
        super().closeEvent(event)
w=Window('Aurora fixture'); w.resize(200,100); w.show()
print('Qt Wayland',QT_VERSION_STR,flush=True)
app.exec_()
