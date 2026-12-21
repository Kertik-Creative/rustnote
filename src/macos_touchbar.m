#import <AppKit/AppKit.h>
#import <Foundation/Foundation.h>
#include <stdint.h>

typedef void (*RustNoteTouchBarCallback)(int32_t action_id);

static RustNoteTouchBarCallback g_callback = NULL;

// Action IDs must match src/touchbar.rs TouchBarAction::from_id
enum {
    ACTION_NEW_PAGE = 1,
    ACTION_NEW_SECTION = 2,
    ACTION_TOOL_TEXT = 3,
    ACTION_TOOL_HEADING = 4,
    ACTION_TOOL_TODO = 5,
    ACTION_TOOL_INK = 6,
    ACTION_TOOL_HIGHLIGHTER = 7,
    ACTION_SEARCH = 8,
    ACTION_TRANSFER = 9,
    ACTION_SAVE = 10,
    ACTION_COLOR_PURPLE = 11,
    ACTION_COLOR_BLUE = 12,
    ACTION_COLOR_GREEN = 13,
    ACTION_COLOR_AMBER = 14,
    ACTION_COLOR_RED = 15,
};

static NSTouchBarItemIdentifier const kIdNewPage = @"com.rustnote.tb.newpage";
static NSTouchBarItemIdentifier const kIdNewSection = @"com.rustnote.tb.newsection";
static NSTouchBarItemIdentifier const kIdToolGroup = @"com.rustnote.tb.tools";
static NSTouchBarItemIdentifier const kIdToolText = @"com.rustnote.tb.tool.text";
static NSTouchBarItemIdentifier const kIdToolHeading = @"com.rustnote.tb.tool.heading";
static NSTouchBarItemIdentifier const kIdToolTodo = @"com.rustnote.tb.tool.todo";
static NSTouchBarItemIdentifier const kIdToolInk = @"com.rustnote.tb.tool.ink";
static NSTouchBarItemIdentifier const kIdToolHighlighter = @"com.rustnote.tb.tool.highlighter";
static NSTouchBarItemIdentifier const kIdColorPopover = @"com.rustnote.tb.colors";
static NSTouchBarItemIdentifier const kIdSearch = @"com.rustnote.tb.search";
static NSTouchBarItemIdentifier const kIdTransfer = @"com.rustnote.tb.transfer";
static NSTouchBarItemIdentifier const kIdSave = @"com.rustnote.tb.save";

static NSTouchBarItemIdentifier const kIdColorPurple = @"com.rustnote.tb.color.purple";
static NSTouchBarItemIdentifier const kIdColorBlue = @"com.rustnote.tb.color.blue";
static NSTouchBarItemIdentifier const kIdColorGreen = @"com.rustnote.tb.color.green";
static NSTouchBarItemIdentifier const kIdColorAmber = @"com.rustnote.tb.color.amber";
static NSTouchBarItemIdentifier const kIdColorRed = @"com.rustnote.tb.color.red";

@interface RustNoteTouchBarDelegate : NSObject <NSTouchBarDelegate>
@property (nonatomic, strong) NSTouchBar *touchBar;
@property (nonatomic, strong) NSMutableDictionary<NSString *, NSButton *> *buttons;
@property (nonatomic, assign) int32_t activeTool;
@end

@implementation RustNoteTouchBarDelegate

- (instancetype)init {
    self = [super init];
    if (self) {
        _buttons = [NSMutableDictionary dictionary];
        _activeTool = ACTION_TOOL_TEXT;
        _touchBar = [[NSTouchBar alloc] init];
        _touchBar.delegate = self;
        _touchBar.customizationIdentifier = @"com.rustnote.main.touchbar";
        _touchBar.defaultItemIdentifiers = @[
            kIdNewPage,
            kIdNewSection,
            NSTouchBarItemIdentifierFixedSpaceSmall,
            kIdToolGroup,
            kIdColorPopover,
            NSTouchBarItemIdentifierFlexibleSpace,
            kIdSearch,
            kIdTransfer,
            kIdSave,
        ];
        _touchBar.customizationAllowedItemIdentifiers = @[
            kIdNewPage,
            kIdNewSection,
            kIdToolGroup,
            kIdColorPopover,
            kIdSearch,
            kIdTransfer,
            kIdSave,
            NSTouchBarItemIdentifierFlexibleSpace,
            NSTouchBarItemIdentifierFixedSpaceSmall,
        ];
    }
    return self;
}

- (void)handleButton:(NSButton *)sender {
    if (g_callback != NULL) {
        g_callback((int32_t)sender.tag);
    }
}

- (NSButton *)makeButtonWithTitle:(NSString *)title
                              tag:(int32_t)tag
                            color:(NSColor *)color
                              key:(NSString *)key {
    NSButton *btn = [NSButton buttonWithTitle:title target:self action:@selector(handleButton:)];
    btn.tag = tag;
    if (color != nil) {
        btn.bezelColor = color;
    }
    if (key != nil) {
        self.buttons[key] = btn;
    }
    return btn;
}

- (NSColor *)oneNotePurple {
    return [NSColor colorWithCalibratedRed:0.467 green:0.098 blue:0.667 alpha:1.0];
}

- (void)updateActiveTool:(int32_t)toolAction {
    self.activeTool = toolAction;
    NSColor *active = [self oneNotePurple];
    NSDictionary<NSString *, NSNumber *> *map = @{
        @"text": @(ACTION_TOOL_TEXT),
        @"heading": @(ACTION_TOOL_HEADING),
        @"todo": @(ACTION_TOOL_TODO),
        @"ink": @(ACTION_TOOL_INK),
        @"highlighter": @(ACTION_TOOL_HIGHLIGHTER),
    };
    for (NSString *key in map) {
        NSButton *btn = self.buttons[key];
        if (btn) {
            btn.bezelColor = ([map[key] intValue] == toolAction) ? active : nil;
        }
    }
}

- (nullable NSTouchBarItem *)touchBar:(NSTouchBar *)touchBar
                makeItemForIdentifier:(NSTouchBarItemIdentifier)identifier {
    if ([identifier isEqualToString:kIdNewPage]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        item.view = [self makeButtonWithTitle:@"+ Page" tag:ACTION_NEW_PAGE color:[self oneNotePurple] key:@"newpage"];
        item.customizationLabel = @"New Page";
        return item;
    }
    if ([identifier isEqualToString:kIdNewSection]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        item.view = [self makeButtonWithTitle:@"+ Sec" tag:ACTION_NEW_SECTION color:nil key:@"newsection"];
        item.customizationLabel = @"New Section";
        return item;
    }
    if ([identifier isEqualToString:kIdToolGroup]) {
        NSArray<NSTouchBarItemIdentifier> *subIds = @[
            kIdToolText, kIdToolHeading, kIdToolTodo, kIdToolInk, kIdToolHighlighter
        ];
        NSMutableArray<NSTouchBarItem *> *items = [NSMutableArray array];
        for (NSTouchBarItemIdentifier subId in subIds) {
            NSTouchBarItem *sub = [self touchBar:touchBar makeItemForIdentifier:subId];
            if (sub) {
                [items addObject:sub];
            }
        }
        NSGroupTouchBarItem *group = [NSGroupTouchBarItem groupItemWithIdentifier:identifier items:items];
        group.customizationLabel = @"Note Tools";
        return group;
    }
    if ([identifier isEqualToString:kIdToolText]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        NSColor *tint = (self.activeTool == ACTION_TOOL_TEXT) ? [self oneNotePurple] : nil;
        item.view = [self makeButtonWithTitle:@"Text" tag:ACTION_TOOL_TEXT color:tint key:@"text"];
        return item;
    }
    if ([identifier isEqualToString:kIdToolHeading]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        NSColor *tint = (self.activeTool == ACTION_TOOL_HEADING) ? [self oneNotePurple] : nil;
        item.view = [self makeButtonWithTitle:@"H1" tag:ACTION_TOOL_HEADING color:tint key:@"heading"];
        return item;
    }
    if ([identifier isEqualToString:kIdToolTodo]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        NSColor *tint = (self.activeTool == ACTION_TOOL_TODO) ? [self oneNotePurple] : nil;
        item.view = [self makeButtonWithTitle:@"Todo" tag:ACTION_TOOL_TODO color:tint key:@"todo"];
        return item;
    }
    if ([identifier isEqualToString:kIdToolInk]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        NSColor *tint = (self.activeTool == ACTION_TOOL_INK) ? [self oneNotePurple] : nil;
        item.view = [self makeButtonWithTitle:@"Ink" tag:ACTION_TOOL_INK color:tint key:@"ink"];
        return item;
    }
    if ([identifier isEqualToString:kIdToolHighlighter]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        NSColor *tint = (self.activeTool == ACTION_TOOL_HIGHLIGHTER) ? [self oneNotePurple] : nil;
        item.view = [self makeButtonWithTitle:@"Hilite" tag:ACTION_TOOL_HIGHLIGHTER color:tint key:@"highlighter"];
        return item;
    }
    if ([identifier isEqualToString:kIdColorPopover]) {
        NSPopoverTouchBarItem *popover = [[NSPopoverTouchBarItem alloc] initWithIdentifier:identifier];
        popover.collapsedRepresentationLabel = @"Color";
        popover.customizationLabel = @"Ink & Accent Color";
        NSTouchBar *subBar = [[NSTouchBar alloc] init];
        subBar.delegate = self;
        subBar.defaultItemIdentifiers = @[
            kIdColorPurple, kIdColorBlue, kIdColorGreen, kIdColorAmber, kIdColorRed
        ];
        popover.popoverTouchBar = subBar;
        return popover;
    }
    if ([identifier isEqualToString:kIdColorPurple]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        item.view = [self makeButtonWithTitle:@"Purple" tag:ACTION_COLOR_PURPLE color:[self oneNotePurple] key:nil];
        return item;
    }
    if ([identifier isEqualToString:kIdColorBlue]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        item.view = [self makeButtonWithTitle:@"Blue" tag:ACTION_COLOR_BLUE color:[NSColor systemBlueColor] key:nil];
        return item;
    }
    if ([identifier isEqualToString:kIdColorGreen]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        item.view = [self makeButtonWithTitle:@"Green" tag:ACTION_COLOR_GREEN color:[NSColor systemGreenColor] key:nil];
        return item;
    }
    if ([identifier isEqualToString:kIdColorAmber]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        item.view = [self makeButtonWithTitle:@"Amber" tag:ACTION_COLOR_AMBER color:[NSColor systemOrangeColor] key:nil];
        return item;
    }
    if ([identifier isEqualToString:kIdColorRed]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        item.view = [self makeButtonWithTitle:@"Red" tag:ACTION_COLOR_RED color:[NSColor systemRedColor] key:nil];
        return item;
    }
    if ([identifier isEqualToString:kIdSearch]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        item.view = [self makeButtonWithTitle:@"Find" tag:ACTION_SEARCH color:nil key:@"search"];
        item.customizationLabel = @"Search Notes";
        return item;
    }
    if ([identifier isEqualToString:kIdTransfer]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        item.view = [self makeButtonWithTitle:@"Import" tag:ACTION_TRANSFER color:[NSColor systemIndigoColor] key:@"transfer"];
        item.customizationLabel = @"Transfer from OneNote";
        return item;
    }
    if ([identifier isEqualToString:kIdSave]) {
        NSCustomTouchBarItem *item = [[NSCustomTouchBarItem alloc] initWithIdentifier:identifier];
        item.view = [self makeButtonWithTitle:@"Save" tag:ACTION_SAVE color:nil key:@"save"];
        item.customizationLabel = @"Save";
        return item;
    }
    return nil;
}

@end

static RustNoteTouchBarDelegate *g_delegate = nil;

static void attach_on_main_thread(void) {
    NSApplication *app = [NSApplication sharedApplication];
    if (!app) {
        return;
    }
    if (@available(macOS 10.12.2, *)) {
        app.automaticCustomizeTouchBarMenuItemEnabled = YES;
        if (!g_delegate) {
            g_delegate = [[RustNoteTouchBarDelegate alloc] init];
        }
        NSWindow *target = app.keyWindow ?: app.mainWindow;
        if (!target && app.windows.count > 0) {
            target = app.windows.firstObject;
        }
        if (target && [target respondsToSelector:@selector(setTouchBar:)]) {
            target.touchBar = g_delegate.touchBar;
        }
    }
}

int32_t rustnote_touchbar_is_available(void) {
    if (@available(macOS 10.12.2, *)) {
        return 1;
    }
    return 0;
}

int32_t rustnote_touchbar_attach(RustNoteTouchBarCallback callback) {
    g_callback = callback;
    if ([NSThread isMainThread]) {
        attach_on_main_thread();
        return g_delegate != nil ? 1 : 0;
    }
    dispatch_async(dispatch_get_main_queue(), ^{
        attach_on_main_thread();
    });
    return 1;
}

void rustnote_touchbar_set_active_tool(int32_t tool_action_id) {
    if ([NSThread isMainThread]) {
        if (g_delegate) {
            [g_delegate updateActiveTool:tool_action_id];
        }
    } else {
        dispatch_async(dispatch_get_main_queue(), ^{
            if (g_delegate) {
                [g_delegate updateActiveTool:tool_action_id];
            }
        });
    }
}
