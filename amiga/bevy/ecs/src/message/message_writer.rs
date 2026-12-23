use crate::{
    change_detection::{DetectChangesMut, Tick},
    component::ComponentId,
    message::{Message, MessageId, Messages, WriteBatchIds},
    system::{Plan, ResMut, SystemAccess, SystemMeta, SystemParam, SystemParamValidationError, Watched},
    world::{unsafe_world_cell::UnsafeWorldCell, World},
};
use bevy_utils::prelude::DebugName;
use core::mem::offset_of;

/// Writes [`Message`]s of type `T`.
///
/// This system parameter takes exclusive access to the [`Messages<T>`] resource,
/// so a system cannot also have a [`MessageReader`](super::MessageReader) parameter of the same type.
/// If you need to both read and write messages of the same type,
/// use [`MessageMutator`](super::MessageMutator).
///
/// # Usage
///
/// `MessageWriter`s are usually declared as a [`SystemParam`].
/// ```
/// # use bevy_ecs::prelude::*;
///
/// #[derive(Message)]
/// pub struct MyMessage(String); // Custom message type.
/// fn my_system(mut writer: MessageWriter<MyMessage>) {
///     writer.write(MyMessage("My custom payload!".to_string()));
/// }
///
/// # bevy_ecs::system::assert_is_system(my_system);
/// ```
///
/// # Concurrency
///
/// `MessageWriter` param has [`ResMut<Messages<T>>`](Messages) inside. So two systems declaring `MessageWriter<T>` params
/// for the same message type won't be executed concurrently.
///
/// # Untyped messages
///
/// `MessageWriter` can only write messages of one specific type, which must be known at compile-time.
/// This is not a problem most of the time, but you may find a situation where you cannot know
/// ahead of time every kind of message you'll need to write. In this case, you can use the "type-erased message" pattern.
///
/// ```
/// # use bevy_ecs::{prelude::*, message::Messages};
/// # #[derive(Message)]
/// # pub struct MyMessage;
/// fn write_untyped(mut commands: Commands) {
///     // Write a message of a specific type without having to declare that
///     // type as a SystemParam.
///     //
///     // Effectively, we're just moving the type parameter from the /type/ to the /method/,
///     // which allows one to do all kinds of clever things with type erasure, such as sending
///     // custom messages to unknown 3rd party plugins (modding API).
///     //
///     // NOTE: the message won't actually be sent until commands get applied during
///     // apply_deferred.
///     commands.queue(|w: &mut World| {
///         w.write_message(MyMessage);
///     });
/// }
/// ```
/// Note that this is considered *non-idiomatic*, and should only be used when `MessageWriter` will not work.
///
/// [`Observer`]: crate::observer::Observer
// CHANGED for the Amiga: the implementation is not derived, so that it can say what it watches.
pub struct MessageWriter<'w, M: Message> {
    messages: ResMut<'w, Messages<M>>,
}

type Messagebox<M> = ResMut<'static, Messages<M>>;

// SAFETY: the resource is accessed as `ResMut` does it, and nothing else
unsafe impl<M: Message> SystemParam for MessageWriter<'_, M> {
    type State = ComponentId;
    type Item<'w, 's> = MessageWriter<'w, M>;

    fn init_state(world: &mut World) -> Self::State {
        Messagebox::<M>::init_state(world)
    }

    fn init_access(id: &Self::State, meta: &mut SystemMeta, access: &mut SystemAccess, world: &mut World) {
        Messagebox::<M>::init_access(id, meta, access, world);
    }

    /// Whether somebody else writes makes no difference to a system that only writes, but its own words must be seen.
    fn watch(&id: &Self::State, watched: &mut Watched) {
        watched.words(id);
    }

    fn plan<'w, 's>(plan: &mut Plan, state: usize, item: usize) {
        plan.write(
            || super::no_messages(DebugName::type_name::<Self>()),
            state,
            item + offset_of!(Self, messages),
        );
    }

    #[inline]
    unsafe fn get_param<'w, 's>(
        id: &'s mut Self::State,
        meta: &SystemMeta,
        world: UnsafeWorldCell<'w>,
        change_tick: Tick,
    ) -> Result<Self::Item<'w, 's>, SystemParamValidationError> {
        // SAFETY: Upheld by caller
        unsafe { Self::get_param_or_none(id, meta, world, change_tick) }
            .ok_or_else(|| super::no_messages(DebugName::type_name::<Self>()))
    }

    #[inline]
    unsafe fn get_param_or_none<'w, 's>(
        id: &'s mut Self::State,
        meta: &SystemMeta,
        world: UnsafeWorldCell<'w>,
        change_tick: Tick,
    ) -> Option<Self::Item<'w, 's>> {
        // SAFETY: Upheld by caller
        Some(MessageWriter { messages: unsafe { Messagebox::<M>::get_param_or_none(id, meta, world, change_tick) }? })
    }
}

impl<'w, M: Message> MessageWriter<'w, M> {
    /// Writes an `message`, which can later be read by [`MessageReader`](super::MessageReader)s.
    /// This method returns the [ID](`MessageId`) of the written `message`.
    ///
    /// See [`Messages`] for details.
    #[doc(alias = "send")]
    #[track_caller]
    pub fn write(&mut self, message: M) -> MessageId<M> {
        self.messages.write(message)
    }

    /// Writes a list of `messages` all at once, which can later be read by [`MessageReader`](super::MessageReader)s.
    /// This is more efficient than writing each message individually.
    /// This method returns the [IDs](`MessageId`) of the written `messages`.
    ///
    /// See [`Messages`] for details.
    #[doc(alias = "send_batch")]
    #[track_caller]
    pub fn write_batch(&mut self, messages: impl IntoIterator<Item = M>) -> WriteBatchIds<M> {
        // CHANGED for the Amiga: a batch with nothing in it is no change. Rules that only pass messages on write one in every round,
        // and it kept all awake that read those messages.
        let list = self.messages.bypass_change_detection();
        let before = list.message_count;
        let ids = list.write_batch(messages);
        if self.messages.message_count != before {
            self.messages.set_changed();
        }
        ids
    }

    /// Writes the default value of the message. Useful when the message is an empty struct.
    /// This method returns the [ID](`MessageId`) of the written `message`.
    ///
    /// See [`Messages`] for details.
    #[doc(alias = "send_default")]
    #[track_caller]
    pub fn write_default(&mut self) -> MessageId<M>
    where
        M: Default,
    {
        self.messages.write_default()
    }
}
