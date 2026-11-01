//! Swing/AWT GUI types named by in-scope signatures (PORTING.md v2.3 "External libraries", "GUI
//! types"). No GUI is in port scope, so each type is an uninhabited stand-in: a value can never
//! exist, and a method returning one can only have the `unreachable!("GUI-only: <Java file>:<line>")`
//! default body (the CLI's `getGuiContext()` is null, so no in-scope implementor exists).
//! Hand-written shared core.

/// `javax.swing.JComponent` (ISettingsGroup.buildComponent).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JComponent {}

/// `javax.swing.JFrame` (JadxGuiContext.getMainFrame).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JFrame {}

/// `javax.swing.Icon` (ITreeNode.getIcon).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {}

/// `javax.swing.ImageIcon` (JadxGuiContext.getSVGIcon).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageIcon {}

/// `javax.swing.KeyStroke` (named only in JadxGuiContext javadoc).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStroke {}

/// `javax.swing.tree.TreeNode`: empty marker supertrait (`ITreeNode: TreeNode`). Its inherited
/// methods are not declared: nothing in scope calls them.
pub trait TreeNode {}
