#include "flutter_window.h"

#include <flutter/standard_method_codec.h>

#include <optional>

#include "flutter/generated_plugin_registrant.h"

FlutterWindow::FlutterWindow(const flutter::DartProject& project)
    : project_(project) {}

FlutterWindow::~FlutterWindow() {}

bool FlutterWindow::OnCreate() {
  if (!Win32Window::OnCreate()) {
    return false;
  }

  RECT frame = GetClientArea();

  // The size here must match the window dimensions to avoid unnecessary surface
  // creation / destruction in the startup path.
  flutter_controller_ = std::make_unique<flutter::FlutterViewController>(
      frame.right - frame.left, frame.bottom - frame.top, project_);
  // Ensure that basic setup of the controller was successful.
  if (!flutter_controller_->engine() || !flutter_controller_->view()) {
    return false;
  }
  RegisterPlugins(flutter_controller_->engine());
  SetChildContent(flutter_controller_->view()->GetNativeWindow());

  small_channel_ = std::make_unique<flutter::MethodChannel<flutter::EncodableValue>>(
      flutter_controller_->engine()->messenger(), "lectusplay/small", &flutter::StandardMethodCodec::GetInstance());
  small_channel_->SetMethodCallHandler([this](const auto& call, auto result) {
    if (call.method_name() == "set") {
      const bool* on = call.arguments() ? std::get_if<bool>(call.arguments()) : nullptr;
      SetSmall(on && *on);
    } else if (call.method_name() == "drag") {
      ReleaseCapture();
      PostMessage(GetHandle(), WM_NCLBUTTONDOWN, HTCAPTION, 0);
    }
    result->Success(flutter::EncodableValue(true));
  });

  flutter_controller_->engine()->SetNextFrameCallback([&]() {
    this->Show();
  });

  // Flutter can complete the first frame before the "show window" callback is
  // registered. The following call ensures a frame is pending to ensure the
  // window is shown. It is a no-op if the first frame hasn't completed yet.
  flutter_controller_->ForceRedraw();

  return true;
}

void FlutterWindow::SetSmall(bool on) {
  if (on == small_) return;
  small_ = on;
  HWND hwnd = GetHandle();
  if (on) {
    GetWindowPlacement(hwnd, &large_);
    ShowWindow(hwnd, SW_RESTORE);
    style_ = GetWindowLongPtr(hwnd, GWL_STYLE);
    SetWindowLongPtr(hwnd, GWL_STYLE, (style_ & ~(WS_CAPTION | WS_MAXIMIZE)) | WS_THICKFRAME);
    MONITORINFO m = {sizeof(MONITORINFO)};
    GetMonitorInfo(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &m);
    const UINT dpi = GetDpiForWindow(hwnd);
    const int w = MulDiv(480, dpi, 96), h = MulDiv(270, dpi, 96), edge = MulDiv(24, dpi, 96);
    SetWindowPos(hwnd, HWND_TOPMOST, m.rcWork.right - w - edge, m.rcWork.bottom - h - edge, w, h, SWP_FRAMECHANGED);
  } else {
    SetWindowLongPtr(hwnd, GWL_STYLE, style_);
    SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED);
    SetWindowPlacement(hwnd, &large_);
  }
}

void FlutterWindow::OnDestroy() {
  if (flutter_controller_) {
    flutter_controller_ = nullptr;
  }

  Win32Window::OnDestroy();
}

LRESULT
FlutterWindow::MessageHandler(HWND hwnd, UINT const message,
                              WPARAM const wparam,
                              LPARAM const lparam) noexcept {
  // Give Flutter, including plugins, an opportunity to handle window messages.
  if (flutter_controller_) {
    std::optional<LRESULT> result =
        flutter_controller_->HandleTopLevelWindowProc(hwnd, message, wparam,
                                                      lparam);
    if (result) {
      return *result;
    }
  }

  switch (message) {
    case WM_FONTCHANGE:
      flutter_controller_->engine()->ReloadSystemFonts();
      break;
  }

  return Win32Window::MessageHandler(hwnd, message, wparam, lparam);
}
