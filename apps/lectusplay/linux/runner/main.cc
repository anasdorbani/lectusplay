#include "my_application.h"

int main(int argc, char** argv) {
  // The app brings its own libva, which must still find the drivers of the graphics card wherever this system keeps them.
  g_setenv("LIBVA_DRIVERS_PATH", "/usr/lib/x86_64-linux-gnu/dri:/usr/lib64/dri:/usr/lib64/dri-nonfree:/usr/lib64/dri-freeworld:/usr/lib/dri:/run/opengl-driver/lib/dri", FALSE);
  // media_kit looks for libmpv in two places, and in one of them only this finds the app's own instead of the system's. Two different ones crash.
  g_autofree gchar* self = g_file_read_link("/proc/self/exe", nullptr);
  if (self != nullptr) {
    g_autofree gchar* folder = g_path_get_dirname(self);
    g_autofree gchar* own = g_build_filename(folder, "lib", "libmpv.so.2", nullptr);
    if (g_file_test(own, G_FILE_TEST_EXISTS)) g_setenv("LIBMPV_LIBRARY_PATH", own, TRUE);
  }
  g_autoptr(MyApplication) app = my_application_new();
  return g_application_run(G_APPLICATION(app), argc, argv);
}
