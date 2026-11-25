use crate::model::block::BlockTypeId;

use super::validators::{
    BookmarkPropertyValidator, CalloutPropertyValidator, CodePropertyValidator,
    EmptyPropertyValidator, FilePropertyValidator, HeadingPropertyValidator,
    ImagePropertyValidator, MentionInlineValidator, NumberedListPropertyValidator,
    TablePropertyValidator, TodoPropertyValidator, TogglePropertyValidator,
};
use super::{BlockDefinition, BlockRegistry, ChildConstraint, TextCapability};

/// Canonical built-in block type IDs (`docs/architecture/idea-sdk.md` §4.2).
pub mod builtin {
    pub const PARAGRAPH: &str = "core.paragraph";
    pub const HEADING: &str = "core.heading";
    pub const BULLET_LIST_ITEM: &str = "core.bullet_list_item";
    pub const NUMBERED_LIST_ITEM: &str = "core.numbered_list_item";
    pub const TODO_ITEM: &str = "core.todo_item";
    pub const QUOTE: &str = "core.quote";
    pub const CALLOUT: &str = "core.callout";
    pub const TOGGLE: &str = "core.toggle";
    pub const DIVIDER: &str = "core.divider";
    pub const IMAGE: &str = "core.image";
    pub const FILE: &str = "core.file";
    pub const CODE: &str = "core.code";
    pub const BOOKMARK: &str = "core.bookmark";
    pub const TABLE: &str = "core.table";

    /// Built-in inline entity kind for `@` user/page/date mentions.
    pub const INLINE_MENTION: &str = "inline.mention";

    pub const ALL: &[&str] = &[
        PARAGRAPH,
        HEADING,
        BULLET_LIST_ITEM,
        NUMBERED_LIST_ITEM,
        TODO_ITEM,
        QUOTE,
        CALLOUT,
        TOGGLE,
        DIVIDER,
        IMAGE,
        FILE,
        CODE,
        BOOKMARK,
        TABLE,
    ];
}

fn bt(id: &'static str) -> BlockTypeId {
    BlockTypeId::from_static(id)
}

fn text_convertible_targets() -> Vec<BlockTypeId> {
    vec![
        bt(builtin::PARAGRAPH),
        bt(builtin::HEADING),
        bt(builtin::BULLET_LIST_ITEM),
        bt(builtin::NUMBERED_LIST_ITEM),
        bt(builtin::TODO_ITEM),
        bt(builtin::QUOTE),
        bt(builtin::CALLOUT),
        bt(builtin::TOGGLE),
        bt(builtin::CODE),
    ]
}

fn list_child_types() -> Vec<BlockTypeId> {
    vec![
        bt(builtin::PARAGRAPH),
        bt(builtin::BULLET_LIST_ITEM),
        bt(builtin::NUMBERED_LIST_ITEM),
        bt(builtin::TODO_ITEM),
        bt(builtin::QUOTE),
        bt(builtin::CALLOUT),
        bt(builtin::TOGGLE),
        bt(builtin::CODE),
    ]
}

pub(super) fn register_builtins(reg: &mut BlockRegistry) {
    let convertible = text_convertible_targets();
    let list_children = list_child_types();

    // 1. core.paragraph
    reg.register(BlockDefinition {
        type_id: bt(builtin::PARAGRAPH),
        text_capability: TextCapability::RichText,
        child_constraint: ChildConstraint::Disallowed,
        convertible_to: convertible.clone(),
        validator: Box::new(EmptyPropertyValidator {
            type_id: builtin::PARAGRAPH,
        }),
    });

    // 2. core.heading (H1, H2, H3)
    reg.register(BlockDefinition {
        type_id: bt(builtin::HEADING),
        text_capability: TextCapability::RichText,
        child_constraint: ChildConstraint::Disallowed,
        convertible_to: convertible.clone(),
        validator: Box::new(HeadingPropertyValidator),
    });

    // 3. core.bullet_list_item
    reg.register(BlockDefinition {
        type_id: bt(builtin::BULLET_LIST_ITEM),
        text_capability: TextCapability::RichText,
        child_constraint: ChildConstraint::OnlyTypes(list_children.clone()),
        convertible_to: convertible.clone(),
        validator: Box::new(EmptyPropertyValidator {
            type_id: builtin::BULLET_LIST_ITEM,
        }),
    });

    // 4. core.numbered_list_item
    reg.register(BlockDefinition {
        type_id: bt(builtin::NUMBERED_LIST_ITEM),
        text_capability: TextCapability::RichText,
        child_constraint: ChildConstraint::OnlyTypes(list_children.clone()),
        convertible_to: convertible.clone(),
        validator: Box::new(NumberedListPropertyValidator),
    });

    // 5. core.todo_item
    reg.register(BlockDefinition {
        type_id: bt(builtin::TODO_ITEM),
        text_capability: TextCapability::RichText,
        child_constraint: ChildConstraint::OnlyTypes(list_children),
        convertible_to: convertible.clone(),
        validator: Box::new(TodoPropertyValidator),
    });

    // 6. core.quote
    reg.register(BlockDefinition {
        type_id: bt(builtin::QUOTE),
        text_capability: TextCapability::RichText,
        child_constraint: ChildConstraint::OnlyTypes(vec![
            bt(builtin::PARAGRAPH),
            bt(builtin::BULLET_LIST_ITEM),
            bt(builtin::NUMBERED_LIST_ITEM),
            bt(builtin::TODO_ITEM),
            bt(builtin::CODE),
        ]),
        convertible_to: convertible.clone(),
        validator: Box::new(EmptyPropertyValidator {
            type_id: builtin::QUOTE,
        }),
    });

    // 7. core.callout
    reg.register(BlockDefinition {
        type_id: bt(builtin::CALLOUT),
        text_capability: TextCapability::RichText,
        child_constraint: ChildConstraint::OnlyTypes(vec![
            bt(builtin::PARAGRAPH),
            bt(builtin::BULLET_LIST_ITEM),
            bt(builtin::NUMBERED_LIST_ITEM),
            bt(builtin::TODO_ITEM),
            bt(builtin::QUOTE),
            bt(builtin::CODE),
            bt(builtin::IMAGE),
            bt(builtin::FILE),
            bt(builtin::BOOKMARK),
            bt(builtin::TABLE),
        ]),
        convertible_to: convertible.clone(),
        validator: Box::new(CalloutPropertyValidator),
    });

    // 8. core.toggle
    reg.register(BlockDefinition {
        type_id: bt(builtin::TOGGLE),
        text_capability: TextCapability::RichText,
        child_constraint: ChildConstraint::AnyRegistered,
        convertible_to: convertible.clone(),
        validator: Box::new(TogglePropertyValidator),
    });

    // 9. core.divider
    reg.register(BlockDefinition {
        type_id: bt(builtin::DIVIDER),
        text_capability: TextCapability::None,
        child_constraint: ChildConstraint::Disallowed,
        convertible_to: vec![bt(builtin::DIVIDER), bt(builtin::PARAGRAPH)],
        validator: Box::new(EmptyPropertyValidator {
            type_id: builtin::DIVIDER,
        }),
    });

    // 10. core.image
    reg.register(BlockDefinition {
        type_id: bt(builtin::IMAGE),
        text_capability: TextCapability::None,
        child_constraint: ChildConstraint::Disallowed,
        convertible_to: vec![bt(builtin::IMAGE)],
        validator: Box::new(ImagePropertyValidator),
    });

    // 11. core.file
    reg.register(BlockDefinition {
        type_id: bt(builtin::FILE),
        text_capability: TextCapability::None,
        child_constraint: ChildConstraint::Disallowed,
        convertible_to: vec![bt(builtin::FILE)],
        validator: Box::new(FilePropertyValidator),
    });

    // 12. core.code
    reg.register(BlockDefinition {
        type_id: bt(builtin::CODE),
        text_capability: TextCapability::PlainText,
        child_constraint: ChildConstraint::Disallowed,
        convertible_to: convertible,
        validator: Box::new(CodePropertyValidator),
    });

    // 13. core.bookmark
    reg.register(BlockDefinition {
        type_id: bt(builtin::BOOKMARK),
        text_capability: TextCapability::None,
        child_constraint: ChildConstraint::Disallowed,
        convertible_to: vec![bt(builtin::BOOKMARK)],
        validator: Box::new(BookmarkPropertyValidator),
    });

    // 14. core.table
    reg.register(BlockDefinition {
        type_id: bt(builtin::TABLE),
        text_capability: TextCapability::None,
        child_constraint: ChildConstraint::Disallowed,
        convertible_to: vec![bt(builtin::TABLE)],
        validator: Box::new(TablePropertyValidator),
    });

    // Built-in inline.mention validator
    reg.register_inline_validator(Box::new(MentionInlineValidator));
}
