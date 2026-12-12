// Sonora — Qt 6 entry point.
//
// The window itself lives in QML; this file only creates the application and
// loads the QML module that CXX-Qt registered (URI `io.sonora.qt`).

#include <QtGui/QGuiApplication>
#include <QtQml/QQmlApplicationEngine>

int
main(int argc, char* argv[])
{
  QGuiApplication app(argc, argv);
  QGuiApplication::setApplicationName(QStringLiteral("Sonora"));
  QGuiApplication::setApplicationDisplayName(QStringLiteral("Sonora"));
  QGuiApplication::setOrganizationName(QStringLiteral("Sonora"));
  QGuiApplication::setApplicationVersion(QStringLiteral("0.1.0"));

  QQmlApplicationEngine engine;

  const QUrl url(QStringLiteral("qrc:/qt/qml/io/sonora/qt/qml/Main.qml"));
  QObject::connect(
    &engine,
    &QQmlApplicationEngine::objectCreated,
    &app,
    [url](QObject* obj, const QUrl& objUrl) {
      if (!obj && url == objUrl)
        QCoreApplication::exit(-1);
    },
    Qt::QueuedConnection);

  engine.load(url);

  return app.exec();
}
