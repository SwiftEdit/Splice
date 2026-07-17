#include <QApplication>

int main(int argc, char *argv[])
{
    QApplication app(argc, argv);
    app.setApplicationName("SwiftEdit Video");
    app.setApplicationVersion("0.1.0");
    app.setOrganizationName("SwiftEdit");

    return app.exec();
}
