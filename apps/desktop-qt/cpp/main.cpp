// Sonora — Qt 6 entry point.
//
// The window itself lives in QML; this file creates the application, installs
// the Qt Quick Basic style (every control is styled by Sonora), registers the
// C++ preferences singleton and loads the CXX-Qt module `io.sonora.qt`.

#include "preferences.h"

#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/qqml.h>
#include <QtQuickControls2/QQuickStyle>

int
main(int argc, char* argv[])
{
  QGuiApplication app(argc, argv);
  QGuiApplication::setApplicationName(QStringLiteral("Sonora"));
  QGuiApplication::setApplicationDisplayName(QStringLiteral("Sonora"));
  QGuiApplication::setOrganizationName(QStringLiteral("Sonora"));
  QGuiApplication::setApplicationVersion(QStringLiteral("0.1.0"));
  QGuiApplication::setDesktopFileName(QStringLiteral("io.sonora.Sonora"));
  QGuiApplication::setWindowIcon(QIcon(QStringLiteral(":/assets/sonora_logo.png")));

  QQuickStyle::setStyle(QStringLiteral("Basic"));

  // Presentation settings and the QTranslator. Registered before the engine so
  // the saved language is already active when the first binding is evaluated.
  Preferences preferences;
  qmlRegisterSingletonInstance(
    "io.sonora.core", 1, 0, "Preferences", &preferences);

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
