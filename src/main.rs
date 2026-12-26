use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, RichText, Rounding, Sense, Shape,
    Stroke, Vec2,
};

fn main() -> eframe::Result {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 620.0])
            .with_title("Rust Humming Paint 4.0 (100% more Rust!)"),
        ..Default::default()
    };

    eframe::run_native(
        "Rust Humming Paint 4.0 (100% more Rust!)",
        native_options,
        Box::new(|_cc| Ok(Box::new(PaintApp::default()))),
    )
}

/// Инструменты рисования (аналог `current_mode` в Python)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToolMode {
    Pencil,
    Eraser,
    Square,
    Circle,
    Text,
}

impl ToolMode {
    fn label(self) -> &'static str {
        match self {
            ToolMode::Pencil => "Pencil",
            ToolMode::Eraser => "Eraser",
            ToolMode::Square => "Square",
            ToolMode::Circle => "Circle",
            ToolMode::Text => "Text",
        }
    }

    /// Подбираем ближайший системный курсор для каждого режима
    fn cursor_icon(self) -> CursorIcon {
        match self {
            ToolMode::Pencil => CursorIcon::Crosshair,
            ToolMode::Eraser => CursorIcon::Cell, // аналог "dotbox"
            ToolMode::Square | ToolMode::Circle => CursorIcon::Crosshair,
            ToolMode::Text => CursorIcon::Text,   // аналог "xterm"
        }
    }
}

/// Зафиксированный элемент на холсте (аналог объектов внутри `tk.Canvas`)
#[derive(Debug, Clone)]
enum DrawnItem {
    Stroke {
        points: Vec<Pos2>,
        color: Color32,
        width: f32,
    },
    Rect {
        start: Pos2,
        end: Pos2,
        color: Color32,
        width: f32,
    },
    Ellipse {
        start: Pos2,
        end: Pos2,
        color: Color32,
        width: f32,
    },
    Text {
        pos: Pos2,
        content: String,
        color: Color32,
        font_size: f32,
    },
}

/// Активное диалоговое окно (замена блокирующих `simpledialog` и `colorchooser`)
#[derive(Debug, Clone)]
enum ActiveDialog {
    TextInput {
        pos: Pos2,
        buffer: String,
        just_opened: bool,
    },
    CustomWidth {
        value: u32,
    },
    FontSize {
        value: u32,
    },
    ColorPicker,
}

/// Всё состояние приложения в одной структуре вместо глобальных переменных
struct PaintApp {
    current_mode: ToolMode,
    current_color: Color32,
    current_width: f32,
    current_font_size: f32,
    canvas_bg_color: Color32,

    /// Список всех нарисованных объектов (в координатах относительно левого верхнего угла холста)
    items: Vec<DrawnItem>,

    /// Текущий незавершённый штрих (карандаш/ластик)
    active_stroke: Option<DrawnItem>,

    /// Точки для временного пунктирного предпросмотра квадрата/круга
    shape_start: Option<Pos2>,
    shape_current: Option<Pos2>,

    /// Открытое в данный момент модальное окно
    active_dialog: Option<ActiveDialog>,
}

impl Default for PaintApp {
    fn default() -> Self {
        println!("Thickness set to: 1px");
        println!("Mode: pencil");
        Self {
            current_mode: ToolMode::Pencil,
            current_color: Color32::BLACK,
            current_width: 1.0,
            current_font_size: 12.0,
            canvas_bg_color: Color32::WHITE,
            items: Vec::new(),
            active_stroke: None,
            shape_start: None,
            shape_current: None,
            active_dialog: None,
        }
    }
}

impl PaintApp {
    fn activate_mode(&mut self, mode: ToolMode) {
        if self.current_mode == mode {
            return;
        }
        self.current_mode = mode;
        // Сбрасываем незавершённые действия при смене инструмента
        self.active_stroke = None;
        self.shape_start = None;
        self.shape_current = None;
        println!("Mode: {:?}", mode);
    }

    fn get_drawing_color(&self) -> Color32 {
        if self.current_mode == ToolMode::Eraser {
            self.canvas_bg_color
        } else {
            self.current_color
        }
    }

    fn set_width(&mut self, width: f32) {
        self.current_width = width.clamp(1.0, 100.0);
        println!("Thickness set to: {}px", self.current_width as u32);
    }

    fn clear_canvas(&mut self) {
        self.items.clear();
        self.active_stroke = None;
        self.shape_start = None;
        self.shape_current = None;
    }

    /// Контрастный цвет текста для кнопки Color (белый на тёмном, чёрный на светлом)
    fn contrast_text_color(bg: Color32) -> Color32 {
        let brightness = (bg.r() as f32 + bg.g() as f32 + bg.b() as f32) / (3.0 * 255.0);
        if brightness < 0.5 {
            Color32::WHITE
        } else {
            Color32::BLACK
        }
    }

    /// Верхняя панель инструментов (аналог `controls_frame`)
    fn draw_toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("controls_panel").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                // Кнопки режимов с подсветкой активной (аналог SUNKEN / RAISED)
                let modes = [
                    ToolMode::Pencil,
                    ToolMode::Eraser,
                    ToolMode::Square,
                    ToolMode::Circle,
                    ToolMode::Text,
                ];
                for mode in modes {
                    let is_active = self.current_mode == mode;
                    let btn = egui::SelectableLabel::new(is_active, mode.label());
                    if ui.add_sized([56.0, 24.0], btn).clicked() {
                        self.activate_mode(mode);
                    }
                }

                ui.separator();

                // Кнопка выбора цвета с динамическим фоном и контрастным текстом
                let fg = Self::contrast_text_color(self.current_color);
                let color_btn = egui::Button::new(RichText::new("Color").color(fg))
                    .fill(self.current_color);
                if ui.add_sized([56.0, 24.0], color_btn).clicked() {
                    self.active_dialog = Some(ActiveDialog::ColorPicker);
                }

                ui.separator();

                // Выбор толщины линии
                ui.label("Width:");
                for preset in [1, 3, 5, 10] {
                    let is_selected = (self.current_width - preset as f32).abs() < f32::EPSILON;
                    let btn = egui::SelectableLabel::new(is_selected, preset.to_string());
                    if ui.add_sized([24.0, 24.0], btn).clicked() {
                        self.set_width(preset as f32);
                    }
                }
                if ui.add_sized([26.0, 24.0], egui::Button::new("...")).clicked() {
                    self.active_dialog = Some(ActiveDialog::CustomWidth {
                        value: self.current_width as u32,
                    });
                }

                ui.separator();

                // Кнопка размера шрифта
                if ui.add_sized([68.0, 24.0], egui::Button::new("Font Size")).clicked() {
                    self.active_dialog = Some(ActiveDialog::FontSize {
                        value: self.current_font_size as u32,
                    });
                }

                // Кнопка "Clear All", прижатая к правому краю (аналог `pack(side=tk.RIGHT)`)
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_sized([72.0, 24.0], egui::Button::new("Clear All")).clicked() {
                        self.clear_canvas();
                    }
                });
            });
            ui.add_space(4.0);
        });
    }

    /// Отрисовка и обработка ввода на холсте (аналог `tk.Canvas` и биндов мыши)
    fn draw_canvas(&mut self, ctx: &egui::Context) {
        let canvas_frame = egui::Frame::none().fill(self.canvas_bg_color);

        egui::CentralPanel::default()
            .frame(canvas_frame)
            .show(ctx, |ui| {
                let (response, painter) =
                    ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
                let rect = response.rect;

                // Меняем курсор только когда мышь над холстом и нет открытых диалогов
                if response.hovered() && self.active_dialog.is_none() {
                    ctx.set_cursor_icon(self.current_mode.cursor_icon());
                }

                // Обрабатываем события мыши (только если модальное окно закрыто)
                if self.active_dialog.is_none() {
                    self.handle_canvas_input(ctx, &response, rect);
                }

                // Преобразование из локальных координат холста в экранные
                let to_screen = |p: Pos2| rect.min + p.to_vec2();

                // 1. Рисуем все сохранённые объекты
                for item in &self.items {
                    Self::paint_item(&painter, item, &to_screen);
                }

                // 2. Рисуем активный штрих (в процессе ведения мышью)
                if let Some(stroke) = &self.active_stroke {
                    Self::paint_item(&painter, stroke, &to_screen);
                }

                // 3. Рисуем временный серый пунктирный контур для Square / Circle
                if let (Some(start), Some(end)) = (self.shape_start, self.shape_current) {
                    let s = to_screen(start);
                    let e = to_screen(end);
                    let preview_rect = Rect::from_two_pos(s, e);
                    let dash_stroke = Stroke::new(1.0, Color32::GRAY);

                    match self.current_mode {
                        ToolMode::Square => {
                            let corners = [
                                preview_rect.left_top(),
                                preview_rect.right_top(),
                                preview_rect.right_bottom(),
                                preview_rect.left_bottom(),
                                preview_rect.left_top(),
                            ];
                            painter.extend(Shape::dashed_line(&corners, dash_stroke, 4.0, 4.0));
                        }
                        ToolMode::Circle => {
                            let center = preview_rect.center();
                            let radius = preview_rect.size() / 2.0;
                            if radius.x > 0.5 || radius.y > 0.5 {
                                const SEGMENTS: usize = 64;
                                let pts: Vec<Pos2> = (0..=SEGMENTS)
                                    .map(|i| {
                                        let angle = (i as f32 / SEGMENTS as f32)
                                            * std::f32::consts::TAU;
                                        Pos2::new(
                                            center.x + radius.x * angle.cos(),
                                            center.y + radius.y * angle.sin(),
                                        )
                                    })
                                    .collect();
                                painter.extend(Shape::dashed_line(&pts, dash_stroke, 4.0, 4.0));
                            }
                        }
                        _ => {}
                    }
                }
            });
    }

    /// Логика нажатия, перемещения и отпускания ЛКМ (`start_draw`, `draw`, `stop_draw`)
    fn handle_canvas_input(&mut self, ctx: &egui::Context, response: &egui::Response, rect: Rect) {
        let to_canvas = |screen_pos: Pos2| (screen_pos - rect.min).to_pos2();

        let (primary_pressed, primary_down, primary_released, pointer_pos) = ctx.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.interact_pos(),
            )
        });

        // <Button-1>: начало рисования
        if primary_pressed && response.hovered() {
            if let Some(screen_pos) = pointer_pos {
                let pos = to_canvas(screen_pos);
                match self.current_mode {
                    ToolMode::Pencil | ToolMode::Eraser => {
                        self.active_stroke = Some(DrawnItem::Stroke {
                            points: vec![pos],
                            color: self.get_drawing_color(),
                            width: self.current_width,
                        });
                    }
                    ToolMode::Square | ToolMode::Circle => {
                        self.shape_start = Some(pos);
                        self.shape_current = Some(pos);
                    }
                    ToolMode::Text => {
                        self.active_dialog = Some(ActiveDialog::TextInput {
                            pos,
                            buffer: String::new(),
                            just_opened: true,
                        });
                    }
                }
            }
        }

        // <B1-Motion>: ведение мышью с зажатой кнопкой
        if primary_down {
            if let Some(screen_pos) = pointer_pos {
                let pos = to_canvas(screen_pos);
                match self.current_mode {
                    ToolMode::Pencil | ToolMode::Eraser => {
                        if let Some(DrawnItem::Stroke { points, .. }) = &mut self.active_stroke {
                            if points.last().copied() != Some(pos) {
                                points.push(pos);
                            }
                        }
                    }
                    ToolMode::Square | ToolMode::Circle => {
                        if self.shape_start.is_some() {
                            self.shape_current = Some(pos);
                        }
                    }
                    ToolMode::Text => {}
                }
            }
        }

        // <ButtonRelease-1>: завершение и сохранение фигуры
        if primary_released {
            if let Some(stroke) = self.active_stroke.take() {
                self.items.push(stroke);
            }

            if let Some(start) = self.shape_start.take() {
                let mut end = self
                    .shape_current
                    .take()
                    .or_else(|| pointer_pos.map(to_canvas))
                    .unwrap_or(start);

                let effective_width = self.current_width.max(1.0);
                // Повторяем защиту из Python: если кликнули без движения, задаём минимальный размер
                if (start.x - end.x).abs() < f32::EPSILON
                    && (start.y - end.y).abs() < f32::EPSILON
                {
                    end += Vec2::splat(effective_width);
                }

                let item = match self.current_mode {
                    ToolMode::Square => DrawnItem::Rect {
                        start,
                        end,
                        color: self.current_color,
                        width: effective_width,
                    },
                    ToolMode::Circle => DrawnItem::Ellipse {
                        start,
                        end,
                        color: self.current_color,
                        width: effective_width,
                    },
                    _ => return,
                };
                self.items.push(item);
            }
        }
    }

    /// Отрисовка одного элемента через `egui::Painter`
    fn paint_item(painter: &egui::Painter, item: &DrawnItem, to_screen: &impl Fn(Pos2) -> Pos2) {
        match item {
            DrawnItem::Stroke {
                points,
                color,
                width,
            } => {
                if points.is_empty() {
                    return;
                }
                if points.len() == 1 {
                    let p = to_screen(points[0]);
                    if *width <= 1.0 {
                        painter.line_segment(
                            [p, p + Vec2::new(1.0, 0.0)],
                            Stroke::new(1.0, *color),
                        );
                    } else {
                        painter.circle_filled(p, *width / 2.0, *color);
                    }
                } else {
                    let screen_pts: Vec<Pos2> = points.iter().copied().map(to_screen).collect();
                    painter.add(Shape::line(screen_pts.clone(), Stroke::new(*width, *color)));

                    // Закруглённые концы и стыки (аналог `capstyle=tk.ROUND`)
                    if *width > 1.0 {
                        let r = *width / 2.0;
                        for pt in &screen_pts {
                            painter.circle_filled(*pt, r, *color);
                        }
                    }
                }
            }
            DrawnItem::Rect {
                start,
                end,
                color,
                width,
            } => {
                let rect = Rect::from_two_pos(to_screen(*start), to_screen(*end));
                painter.rect_stroke(rect, Rounding::ZERO, Stroke::new(*width, *color));
            }
            DrawnItem::Ellipse {
                start,
                end,
                color,
                width,
            } => {
                let rect = Rect::from_two_pos(to_screen(*start), to_screen(*end));
                painter.add(egui::epaint::EllipseShape::stroke(
                    rect.center(),
                    rect.size() / 2.0,
                    Stroke::new(*width, *color),
                ));
            }
            DrawnItem::Text {
                pos,
                content,
                color,
                font_size,
            } => {
                painter.text(
                    to_screen(*pos),
                    Align2::LEFT_TOP, // аналог `anchor=tk.NW`
                    content,
                    FontId::proportional(*font_size),
                    *color,
                );
            }
        }
    }

    /// Отрисовка всплывающих диалоговых окон
    fn draw_dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.active_dialog.take() else {
            return;
        };

        let mut keep_open = true;
        let escape_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if escape_pressed {
            keep_open = false;
        }

        match &mut dialog {
            ActiveDialog::TextInput {
                pos,
                buffer,
                just_opened,
            } => {
                egui::Window::new("Enter Text")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .show(ctx, |ui| {
                        ui.label("Text to draw:");
                        let resp = ui.text_edit_singleline(buffer);
                        if *just_opened {
                            resp.request_focus();
                            *just_opened = false;
                        }

                        let enter_pressed =
                            resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() || enter_pressed {
                                if !buffer.is_empty() {
                                    self.items.push(DrawnItem::Text {
                                        pos: *pos,
                                        content: buffer.clone(),
                                        color: self.current_color,
                                        font_size: self.current_font_size,
                                    });
                                }
                                keep_open = false;
                            }
                            if ui.button("Cancel").clicked() {
                                keep_open = false;
                            }
                        });
                    });
            }
            ActiveDialog::CustomWidth { value } => {
                egui::Window::new("Line/Outline Thickness")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .show(ctx, |ui| {
                        ui.label("Enter thickness (pixels):");
                        ui.add(egui::Slider::new(value, 1..=100).suffix(" px"));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                self.set_width(*value as f32);
                                keep_open = false;
                            }
                            if ui.button("Cancel").clicked() {
                                keep_open = false;
                            }
                        });
                    });
            }
            ActiveDialog::FontSize { value } => {
                egui::Window::new("Font Size")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .show(ctx, |ui| {
                        ui.label("Enter font size (points):");
                        ui.add(egui::Slider::new(value, 6..=120).suffix(" pt"));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                self.current_font_size = *value as f32;
                                println!("Font size set to: {}pt", *value);
                                keep_open = false;
                            }
                            if ui.button("Cancel").clicked() {
                                keep_open = false;
                            }
                        });
                    });
            }
            ActiveDialog::ColorPicker => {
                egui::Window::new("Choose Color")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .show(ctx, |ui| {
                        egui::color_picker::color_picker_color32(
                            ui,
                            &mut self.current_color,
                            egui::color_picker::Alpha::Opaque,
                        );
                        ui.add_space(6.0);
                        if ui.button("Done").clicked() {
                            keep_open = false;
                        }
                    });
            }
        }

        if keep_open {
            self.active_dialog = Some(dialog);
        }
    }
}

impl eframe::App for PaintApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.draw_toolbar(ctx);
        self.draw_canvas(ctx);
        self.draw_dialogs(ctx);
    }
}
