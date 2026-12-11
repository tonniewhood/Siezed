use std::collections::HashMap;
use std::num::{NonZeroU32, TryFromIntError};
use std::path::Path;
use std::rc::Rc;
use std::time;

use clap::Parser;

use seized::render::lights::Light;
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::error::EventLoopError;
use winit::event::{DeviceEvent, ElementState, KeyEvent, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowAttributes, WindowId};

use seized::body::Body;
use seized::canvas::{BlendMode, Canvas};
use seized::math::{Quat, Vec3};
use seized::parsers::scenes::SceneError;
use seized::render::model::ModelHandle;
use seized::render::{Camera, Model, Renderer, Skybox};
use seized::{fill, parsers};

mod args;

const SPEED: f32 = 15.0;
// Radians of rotation per unit of raw mouse motion
const SENSITIVITY: f32 = 0.002;

#[derive(Default)]
struct CameraState {
    pub velocity: Vec3,
    pub cursor_locked: bool,
    pub phi: f32,
    pub theta: f32,
}

struct SimpleApp {
    window: Option<Rc<Window>>,
    fill_ctx: Option<fill::FillContext>,
    width: NonZeroU32,
    height: NonZeroU32,
    renderer: Renderer,
    bodies: Vec<Body>,
    camera: Camera,
    last_tick: time::Instant,
    camera_state: CameraState,
    dirty: bool,
    shift_held: bool,
    cursor_on_screen: bool,
}

impl SimpleApp {
    pub fn new() -> Self {
        SimpleApp {
            window: None,
            fill_ctx: None,
            width: NonZeroU32::new(800).unwrap(),
            height: NonZeroU32::new(600).unwrap(),
            renderer: Renderer::new(Canvas::new(0, 0, 800, 600, BlendMode::Opaque)),
            bodies: Vec::new(),
            camera: Camera::default(),
            last_tick: time::Instant::now(),
            camera_state: CameraState::default(),
            dirty: true,
            shift_held: false,
            cursor_on_screen: false,
        }
    }

    pub fn with_size(mut self, width: u32, height: u32) -> Result<Self, TryFromIntError> {
        self.width = NonZeroU32::try_from(width)?;
        self.height = NonZeroU32::try_from(height)?;
        self.renderer.update_canvas(width, height);

        Ok(self)
    }

    pub fn load_scene(&mut self, scene_filename: &str) -> Result<(), SceneError> {
        let scene = match parsers::scenes::from_json(scene_filename) {
            Ok(s) => s,
            Err(err) => return Err(err),
        };

        let models_built: HashMap<String, ModelHandle> = HashMap::new();
        let mut models: usize = 0;
        for info in scene.models {
            let handle = match models_built.get(&info.filepath.to_string()) {
                Some(h) => *h,
                None => {
                    let Ok(model) = Model::from_obj(Path::new(&info.filepath.to_string())) else {
                        eprintln!("Failed to load model: {}", info.filepath);
                        continue;
                    };
                    self.renderer.append_model(model);
                    let h = ModelHandle { id: models };
                    models += 1;
                    h
                }
            };

            let body = Body::new(info.pose, handle, info.scale_factor);
            self.bodies.push(body);
        }

        scene
            .lights
            .into_iter()
            .for_each(|l| self.renderer.add_light(Light::from(l)));

        self.camera.update(scene.camera.pose, scene.camera.fov);
        self.renderer.set_ambient_light(scene.ambient_light);

        if let Ok(skybox) = Skybox::from_files(scene.skybox.files()) {
            self.renderer.add_skybox(skybox);
        } else {
            eprintln!("Could not build skybox");
        }

        Ok(())
    }

    pub fn run(&mut self) -> Result<(), EventLoopError> {
        let event_loop: EventLoop<()> = EventLoop::new().unwrap();
        event_loop.set_control_flow(ControlFlow::Poll);
        event_loop.run_app(self)
    }
}

impl ApplicationHandler for SimpleApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window = Rc::new(
            event_loop
                .create_window(
                    WindowAttributes::default()
                        .with_inner_size(PhysicalSize::new(self.width.get(), self.height.get())),
                )
                .unwrap(),
        );
        let window_id = window.as_ref().id();
        let mut fill_ctx =
            fill::FillContext::new(Rc::new(event_loop.owned_display_handle())).unwrap();

        match fill_ctx.register_window(window_id, window.clone()) {
            Ok(()) => (),
            Err(_) => eprintln!("Failed to register window with id: {:?}", window_id),
        };

        self.window = Some(window);
        self.fill_ctx = Some(fill_ctx);
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        match event {
            DeviceEvent::MouseMotion { delta } => {
                if self.camera_state.cursor_locked {
                    // Vertical motion pitches (about x), horizontal motion yaws (about y)
                    self.camera_state.phi -= delta.1 as f32 * SENSITIVITY;
                    self.camera_state.theta -= delta.0 as f32 * SENSITIVITY;
                    // Keep pitch just short of straight up/down so the view can't flip over
                    self.camera_state.phi = self.camera_state.phi.clamp(-1.55, 1.55);
                }
            }
            _ => {}
        };
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                self.renderer.update_canvas(size.width, size.height);
                self.dirty = true;
                self.window.as_ref().unwrap().request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if self.dirty {
                    self.renderer.render(
                        &self.camera,
                        self.bodies.iter().map(|b| b.draw_cmd()).collect(),
                    );
                    self.dirty = false;
                }
                if let Err(err) = self.fill_ctx.as_mut().unwrap().present(
                    id,
                    self.renderer.bg_color(),
                    &[self.renderer.canvas()],
                ) {
                    eprintln!("Failed to draw frame: {}", err);
                }
            }
            WindowEvent::CursorEntered { .. } => self.cursor_on_screen = true,
            WindowEvent::CursorLeft { .. } => self.cursor_on_screen = false,
            WindowEvent::CursorMoved { .. } => self.cursor_on_screen = true,
            WindowEvent::KeyboardInput { event, .. } => match event {
                KeyEvent {
                    physical_key: PhysicalKey::Code(KeyCode::KeyQ),
                    repeat: false,
                    ..
                } => {
                    event_loop.exit();
                }
                KeyEvent {
                    physical_key: PhysicalKey::Code(KeyCode::KeyW),
                    repeat: false,
                    ..
                } => {
                    if event.state.is_pressed() {
                        self.camera_state.velocity.z = -SPEED;
                    } else {
                        self.camera_state.velocity.z = 0.0;
                    }
                }
                KeyEvent {
                    physical_key: PhysicalKey::Code(KeyCode::KeyA),
                    repeat: false,
                    ..
                } => {
                    if event.state.is_pressed() {
                        self.camera_state.velocity.x = -SPEED;
                    } else {
                        self.camera_state.velocity.x = 0.0;
                    }
                }
                KeyEvent {
                    physical_key: PhysicalKey::Code(KeyCode::KeyS),
                    repeat: false,
                    ..
                } => {
                    if event.state.is_pressed() {
                        self.camera_state.velocity.z = SPEED;
                    } else {
                        self.camera_state.velocity.z = 0.0;
                    }
                }
                KeyEvent {
                    physical_key: PhysicalKey::Code(KeyCode::KeyD),
                    repeat: false,
                    ..
                } => {
                    if event.state.is_pressed() {
                        self.camera_state.velocity.x = SPEED;
                    } else {
                        self.camera_state.velocity.x = 0.0;
                    }
                }
                KeyEvent {
                    physical_key: PhysicalKey::Code(KeyCode::ShiftLeft),
                    repeat: false,
                    ..
                } => {
                    if event.state.is_pressed() {
                        self.shift_held = true;
                    } else {
                        self.shift_held = false;
                    }
                }
                KeyEvent {
                    physical_key: PhysicalKey::Code(KeyCode::Space),
                    repeat: false,
                    ..
                } => {
                    if event.state.is_pressed() {
                        self.camera_state.velocity.y = if self.shift_held { -SPEED } else { SPEED };
                    } else {
                        self.camera_state.velocity.y = 0.0;
                    }
                }
                KeyEvent {
                    physical_key: PhysicalKey::Code(KeyCode::Tab),
                    state: ElementState::Pressed,
                    repeat: false,
                    ..
                } => {
                    if let Some(window) = &self.window {
                        if !self.camera_state.cursor_locked && self.cursor_on_screen {
                            window
                                .set_cursor_grab(CursorGrabMode::Locked)
                                .expect("Failed??");

                            let win_size = window.inner_size();
                            window
                                .set_cursor_position(PhysicalPosition::new(
                                    win_size.width / 2,
                                    win_size.height / 2,
                                ))
                                .expect("But why?");
                            window.set_cursor_visible(false);
                            self.camera_state.cursor_locked = true;
                        } else {
                            window.set_cursor_grab(CursorGrabMode::None).expect("Why?");
                            window.set_cursor_visible(true);

                            self.camera_state.cursor_locked = false;
                        }
                    }
                }
                _ => {}
            },
            _ => (),
        }
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: winit::event::StartCause) {
        if cause == StartCause::Poll {
            let now = time::Instant::now();
            let dt = now.duration_since(self.last_tick).as_secs_f32();

            // phi/theta are absolute angles, so the rotation is rebuilt from them each frame
            // (camera -> world: yaw about world up, then pitch about the camera's own x)
            let q = Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), self.camera_state.theta)
                * Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), self.camera_state.phi);
            let p = self.camera_state.velocity * dt;

            self.camera.transform(q.rotate(p), q);
            self.dirty = true;
            self.last_tick = time::Instant::now();
            self.window.as_ref().unwrap().request_redraw();
        }
    }
}

fn main() {
    println!("Hallo Werld");
    let args = args::Args::parse();

    let mut app: SimpleApp = match SimpleApp::new().with_size(800, 600) {
        Ok(app) => app,
        Err(err) => panic!("Could not create app: {}", err),
    };

    match app.load_scene(&args.scene) {
        Ok(_) => println!("Loaded Scene '{}'", args.scene),
        Err(err) => panic!("Could not load scene '{}': {}", args.scene, err),
    }

    match app.run() {
        Ok(_) => println!("Exit Success"),
        Err(err) => eprintln!("Error in exit: {}", err),
    }
}
