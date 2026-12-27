// macOS platform shim for OpenInterceptor.
//
// Compiled by build.rs only when targeting macOS (xcrun clang + ar, no extra crates) and
// called from src/platform/macos.rs. It exposes five C functions: one reads a game
// controller through GameController.framework (Xbox, PlayStation, Switch Pro and MFi
// pads with an extended-gamepad profile) and reports it in XInput's layout; one
// reads joysticks, which GameController does not know, through the HID manager; one
// adds up the trackpad's movements; one tells
// whether the game is the active program; the last keeps
// the window out of sight for scripted runs.
//
// Adapted from the Looking Glass macOS port's lg_platform.m (MIT licence).

#import <GameController/GameController.h>
#include <math.h>
#include <stdint.h>

// Must match `OiPad` in src/platform/macos.rs and `PadState` in src/input/gamepad.rs.
typedef struct {
    uint16_t buttons;
    uint8_t lt;
    uint8_t rt;
    int16_t lx;
    int16_t ly;
    int16_t rx;
    int16_t ry;
} OiPad;

// XInput button bits (see Button::bit in src/input/gamepad.rs).
enum {
    OI_DPAD_UP = 0x0001, OI_DPAD_DOWN = 0x0002, OI_DPAD_LEFT = 0x0004, OI_DPAD_RIGHT = 0x0008,
    OI_START = 0x0010, OI_BACK = 0x0020, OI_LEFT_THUMB = 0x0040, OI_RIGHT_THUMB = 0x0080,
    OI_LEFT_SHOULDER = 0x0100, OI_RIGHT_SHOULDER = 0x0200,
    OI_A = 0x1000, OI_B = 0x2000, OI_X = 0x4000, OI_Y = 0x8000,
};

// A stick value (-1...1) as an XInput thumb value.
static int16_t oi_axis(float value) {
    if (value != value) return 0;  // NaN
    if (value > 1.0f) value = 1.0f;
    if (value < -1.0f) value = -1.0f;
    return (int16_t)(value * 32767.0f);
}

// A trigger value (0...1) as an XInput trigger value.
static uint8_t oi_trigger(float value) {
    if (value != value || value <= 0.0f) return 0;
    if (value >= 1.0f) return 255;
    return (uint8_t)(value * 255.0f + 0.5f);
}

// `bit` when the button is held, so buttons can be OR-ed into the mask.
static uint16_t oi_bit(GCControllerButtonInput *button, uint16_t bit) {
    return (button != nil && button.isPressed) ? bit : 0;
}

// The `index`-th connected controller with an extended gamepad profile, or nil.
static GCExtendedGamepad *oi_gamepad(uint32_t index) {
    uint32_t seen = 0;
    for (GCController *controller in [GCController controllers]) {
        GCExtendedGamepad *pad = controller.extendedGamepad;
        if (pad == nil) continue;
        if (seen == index) return pad;
        seen++;
    }
    return nil;
}

// Returns 1 and fills `out` when controller `index` is connected, otherwise 0.
int32_t oi_pad_state(uint32_t index, OiPad *out) {
    if (out == NULL) return 0;
    @autoreleasepool {
        GCExtendedGamepad *pad = oi_gamepad(index);
        if (pad == nil) return 0;
        OiPad s = {0};
        s.buttons = oi_bit(pad.dpad.up, OI_DPAD_UP) | oi_bit(pad.dpad.down, OI_DPAD_DOWN) |
                    oi_bit(pad.dpad.left, OI_DPAD_LEFT) | oi_bit(pad.dpad.right, OI_DPAD_RIGHT) |
                    oi_bit(pad.buttonMenu, OI_START) | oi_bit(pad.buttonOptions, OI_BACK) |
                    oi_bit(pad.leftThumbstickButton, OI_LEFT_THUMB) |
                    oi_bit(pad.rightThumbstickButton, OI_RIGHT_THUMB) |
                    oi_bit(pad.leftShoulder, OI_LEFT_SHOULDER) |
                    oi_bit(pad.rightShoulder, OI_RIGHT_SHOULDER) | oi_bit(pad.buttonA, OI_A) |
                    oi_bit(pad.buttonB, OI_B) | oi_bit(pad.buttonX, OI_X) | oi_bit(pad.buttonY, OI_Y);
        s.lt = oi_trigger(pad.leftTrigger.value);
        s.rt = oi_trigger(pad.rightTrigger.value);
        // GameController and XInput both report stick Y as positive when pushed up.
        s.lx = oi_axis(pad.leftThumbstick.xAxis.value);
        s.ly = oi_axis(pad.leftThumbstick.yAxis.value);
        s.rx = oi_axis(pad.rightThumbstick.xAxis.value);
        s.ry = oi_axis(pad.rightThumbstick.yAxis.value);
        *out = s;
        return 1;
    }
}

// --- Joysticks ---------------------------------------------------------------------------
//
// macOS has a driver for every USB joystick that keeps to the HID standard, but shows them
// to programs only as HID devices: a list of elements (buttons, axes, a hat), each with a
// usage number that says what it is. The manager tells us when a stick comes or goes and
// when an element changes; both arrive on the main thread's run loop, which the window
// library runs once a frame. Nothing here needs the Input Monitoring permission: that
// guards keyboards and mice, and only joysticks are asked for.

#import <AppKit/AppKit.h>
#include <IOKit/hid/IOHIDManager.h>

// Must match `OiStick` in src/platform/macos.rs.
typedef struct {
    uint64_t buttons;  // bit 0 = button 1
    float axes[8];     // X Y Z Rx Ry Rz slider dial, lowest = -1, highest = 1
    uint32_t has;      // which of the axes there are, one bit each
    int32_t hat;       // eighths clockwise from forward; -1 = centred
    uint32_t serial;   // a new number each time a stick is connected
    uint16_t vendor;
    uint16_t product;
    char name[64];     // UTF-8, ends in 0
} OiStick;

enum { OI_MAX_STICKS = 8, OI_AXES = 8 };

// One connected stick: what it reported last, and which element fills which axis.
typedef struct {
    IOHIDDeviceRef device;  // NULL = this place is free
    IOHIDElementRef axis[OI_AXES];
    OiStick state;
} OiStickSlot;

static OiStickSlot oi_sticks[OI_MAX_STICKS];

// The axis (0-7) that an element is by its usage, or -1.
static int oi_axis_of(IOHIDElementRef e) {
    uint32_t page = IOHIDElementGetUsagePage(e), usage = IOHIDElementGetUsage(e);
    if (page == kHIDPage_GenericDesktop && usage >= kHIDUsage_GD_X && usage <= kHIDUsage_GD_Dial)
        return (int)(usage - kHIDUsage_GD_X);
    // Some throttles and pedals name themselves after an aircraft's.
    if (page == kHIDPage_Simulation && usage == kHIDUsage_Sim_Throttle) return 6;
    if (page == kHIDPage_Simulation && usage == kHIDUsage_Sim_Rudder) return 5;
    return -1;
}

// Puts an element's value in its place in the state.
static void oi_stick_value(OiStickSlot *s, IOHIDValueRef value) {
    IOHIDElementRef e = IOHIDValueGetElement(value);
    // (A longer value is a block of data, not a number.)
    if (IOHIDValueGetLength(value) > 4) return;
    CFIndex v = IOHIDValueGetIntegerValue(value);
    CFIndex low = IOHIDElementGetLogicalMin(e), high = IOHIDElementGetLogicalMax(e);
    uint32_t page = IOHIDElementGetUsagePage(e), usage = IOHIDElementGetUsage(e);
    if (page == kHIDPage_Button && usage >= 1 && usage <= 64) {
        uint64_t bit = 1ull << (usage - 1);
        s->state.buttons = v ? s->state.buttons | bit : s->state.buttons & ~bit;
    } else if (page == kHIDPage_GenericDesktop && usage == kHIDUsage_GD_Hatswitch) {
        // A hat has 8 directions, or 4; a value outside its range means centred.
        CFIndex steps = high - low + 1;
        BOOL on = v >= low && v <= high && (steps == 8 || steps == 4);
        s->state.hat = on ? (int32_t)((v - low) * (8 / steps)) : -1;
    } else {
        for (int k = 0; k < OI_AXES; k++) {
            if (s->axis[k] == NULL || !CFEqual(s->axis[k], e) || high <= low) continue;
            float f = 2.0f * (float)(v - low) / (float)(high - low) - 1.0f;
            s->state.axes[k] = f < -1.0f ? -1.0f : f > 1.0f ? 1.0f : f;
        }
    }
}

static OiStickSlot *oi_slot_of(IOHIDDeviceRef device) {
    for (int k = 0; k < OI_MAX_STICKS; k++)
        if (oi_sticks[k].device == device) return &oi_sticks[k];
    return NULL;
}

static uint16_t oi_number(IOHIDDeviceRef device, CFStringRef key) {
    id n = (__bridge id)IOHIDDeviceGetProperty(device, key);
    return [n isKindOfClass:[NSNumber class]] ? [n unsignedShortValue] : 0;
}

static void oi_stick_connected(void *context, IOReturn result, void *sender, IOHIDDeviceRef device) {
    static uint32_t serial;
    // A pad that GameController reads would otherwise count twice.
    if (@available(macOS 11.0, *)) {
        if ([GCController supportsHIDDevice:device]) return;
    }
    OiStickSlot *s = oi_slot_of(NULL);
    if (s == NULL || oi_slot_of(device) != NULL) return;
    *s = (OiStickSlot){0};
    s->state.hat = -1;
    s->state.serial = ++serial;
    s->state.vendor = oi_number(device, CFSTR(kIOHIDVendorIDKey));
    s->state.product = oi_number(device, CFSTR(kIOHIDProductIDKey));
    id name = (__bridge id)IOHIDDeviceGetProperty(device, CFSTR(kIOHIDProductKey));
    if ([name isKindOfClass:[NSString class]])
        [name getCString:s->state.name maxLength:sizeof s->state.name encoding:NSUTF8StringEncoding];
    s->device = (IOHIDDeviceRef)CFRetain(device);
    NSArray *elements = CFBridgingRelease(IOHIDDeviceCopyMatchingElements(device, NULL, kIOHIDOptionsTypeNone));
    for (id item in elements) {
        IOHIDElementRef e = (__bridge IOHIDElementRef)item;
        IOHIDElementType type = IOHIDElementGetType(e);
        if (type != kIOHIDElementTypeInput_Misc && type != kIOHIDElementTypeInput_Axis &&
            type != kIOHIDElementTypeInput_Button)
            continue;
        int k = oi_axis_of(e);
        // A second slider takes the dial's place.
        if (k == 6 && s->axis[6] != NULL) k = 7;
        if (k >= 0 && s->axis[k] == NULL) {
            s->axis[k] = e;  // (lives as long as the device, which the slot holds)
            s->state.has |= 1u << k;
        }
        // Where it stands now: a lever at rest reports nothing until it is moved.
        IOHIDValueRef value = NULL;
        if (IOHIDDeviceGetValue(device, e, &value) == kIOReturnSuccess && value != NULL)
            oi_stick_value(s, value);
    }
}

static void oi_stick_removed(void *context, IOReturn result, void *sender, IOHIDDeviceRef device) {
    OiStickSlot *s = oi_slot_of(device);
    if (s == NULL) return;
    CFRelease(s->device);
    *s = (OiStickSlot){0};
}

static void oi_stick_changed(void *context, IOReturn result, void *sender, IOHIDValueRef value) {
    OiStickSlot *s = oi_slot_of(IOHIDElementGetDevice(IOHIDValueGetElement(value)));
    if (s != NULL) oi_stick_value(s, value);
}

// Fills `out` with the `index`-th connected joystick and returns 1; 0 when there are no
// more. While another program is in front the stick is reported at rest, as macOS does with
// gamepads by itself.
int32_t oi_stick_state(uint32_t index, OiStick *out) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        static IOHIDManagerRef manager;  // kept until the program ends
        manager = IOHIDManagerCreate(kCFAllocatorDefault, kIOHIDOptionsTypeNone);
        NSMutableArray *kinds = [NSMutableArray array];
        for (NSNumber *usage in @[ @(kHIDUsage_GD_Joystick), @(kHIDUsage_GD_MultiAxisController) ])
            [kinds addObject:@{
                @kIOHIDDeviceUsagePageKey : @(kHIDPage_GenericDesktop),
                @kIOHIDDeviceUsageKey : usage
            }];
        IOHIDManagerSetDeviceMatchingMultiple(manager, (__bridge CFArrayRef)kinds);
        IOHIDManagerRegisterDeviceMatchingCallback(manager, oi_stick_connected, NULL);
        IOHIDManagerRegisterDeviceRemovalCallback(manager, oi_stick_removed, NULL);
        IOHIDManagerRegisterInputValueCallback(manager, oi_stick_changed, NULL);
        IOHIDManagerScheduleWithRunLoop(manager, CFRunLoopGetMain(), kCFRunLoopCommonModes);
        IOHIDManagerOpen(manager, kIOHIDOptionsTypeNone);
    });
    if (out == NULL) return 0;
    for (int k = 0; k < OI_MAX_STICKS; k++) {
        if (oi_sticks[k].device == NULL || index-- > 0) continue;
        *out = oi_sticks[k].state;
        if (!NSApp.isActive) {
            out->buttons = 0;
            out->hat = -1;
            for (int a = 0; a < OI_AXES; a++) out->axes[a] = NAN;  // not known
        }
        return 1;
    }
    return 0;
}

// --- The trackpad ------------------------------------------------------------------------
//
// The window library reports two fingers on a trackpad as a mouse wheel and leaves pinches
// out. A local event monitor sees this app's own events before the library does; it adds the
// movements up until the game asks for them, once a frame, and passes every event on.

// Must match `OiTouch` in src/platform/macos.rs.
typedef struct {
    float x;      // two fingers' movement, in points: right and down are positive
    float y;
    float pinch;  // the spread's change: 0.1 = a tenth larger
} OiTouch;

static OiTouch oi_touch_sum;
static BOOL oi_touched;

// Returns 1 and fills `out` when a trackpad was used since the last call, otherwise 0.
int32_t oi_touch(OiTouch *out) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        NSEventMask mask = NSEventMaskScrollWheel | NSEventMaskMagnify;
        [NSEvent addLocalMonitorForEventsMatchingMask:mask handler:^NSEvent *(NSEvent *event) {
            if (event.type == NSEventTypeMagnify) {
                oi_touch_sum.pinch += event.magnification;
                oi_touched = YES;
            } else if (event.phase != NSEventPhaseNone || event.momentumPhase != NSEventPhaseNone) {
                // Only fingers on a surface have phases; a wheel's notches have none.
                oi_touch_sum.x += event.scrollingDeltaX;
                oi_touch_sum.y += event.scrollingDeltaY;
                oi_touched = YES;
            }
            return event;
        }];
    });
    if (out == NULL || !oi_touched) return 0;
    *out = oi_touch_sum;
    oi_touch_sum = (OiTouch){0};
    oi_touched = NO;
    return 1;
}

// --- Background runs (--background) ------------------------------------------------------
//
// The window library brings its window to the front and activates the app without asking.
// For scripted runs that would interrupt whoever is using the computer, so these
// methods are replaced before it starts. A window has to be ordered in for macOS to draw
// it: it goes behind all others, fully transparent, and lets the mouse through.

#import <objc/runtime.h>

static void oi_ignore(id self, SEL cmd, BOOL flag) {}

static BOOL oi_no(id self, SEL cmd) { return NO; }

static BOOL oi_keep_policy(id self, SEL cmd, NSInteger policy) { return YES; }

static void oi_order_back(id self, SEL cmd, id sender) {
    NSWindow *window = self;
    window.alphaValue = 0.0;
    window.ignoresMouseEvents = YES;
    [window orderBack:nil];
}

// The library stops drawing a window that cannot be seen; tell it that this one can.
static NSUInteger oi_visible(id self, SEL cmd) { return NSWindowOcclusionStateVisible; }

static void oi_replace(Class c, SEL name, IMP with) {
    Method m = class_getInstanceMethod(c, name);
    if (m) method_setImplementation(m, with);
}

// Whether this is the active program (1), the one that gets the keys.
int32_t oi_active(void) {
    return NSApp == nil || NSApp.active;
}

void oi_background(void) {
    // Prohibited: no Dock icon, no menu bar, and macOS never makes it the active app. (An
    // accessory app is still activated when a program in front starts it.)
    [[NSApplication sharedApplication] setActivationPolicy:NSApplicationActivationPolicyProhibited];
    oi_replace([NSApplication class], @selector(setActivationPolicy:), (IMP)oi_keep_policy);
    oi_replace([NSApplication class], @selector(activateIgnoringOtherApps:), (IMP)oi_ignore);
    oi_replace([NSWindow class], @selector(canBecomeKeyWindow), (IMP)oi_no);
    oi_replace([NSWindow class], @selector(orderFront:), (IMP)oi_order_back);
    oi_replace([NSWindow class], @selector(makeKeyAndOrderFront:), (IMP)oi_order_back);
    oi_replace([NSWindow class], @selector(occlusionState), (IMP)oi_visible);
}
