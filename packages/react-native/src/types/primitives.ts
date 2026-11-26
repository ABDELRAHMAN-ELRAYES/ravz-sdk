export type BlockIdString = string;
export type ParentKey = 'root' | BlockIdString;
export type EditorModeName = 'editable' | 'readOnly';
export type MarkKindName =
  | 'bold'
  | 'italic'
  | 'underline'
  | 'strikethrough'
  | 'code'
  | 'link'
  | 'textColor'
  | 'highlight';
export type DeleteUnitName = 'grapheme' | 'word' | 'line';
export type ChildConversionPolicyName = 'RejectIfDisallowed' | 'LiftToParent' | 'CascadeDelete';

export type TransactionKindName =
  | 'stateOnly'
  | 'textInsert'
  | 'textDelete'
  | 'formatting'
  | 'blockInsert'
  | 'blockDelete'
  | 'blockMove'
  | 'blockTransform'
  | 'propertyUpdate'
  | 'metadataUpdate'
  | 'paste'
  | 'undo'
  | 'redo'
  | 'documentReplace';

export type TransactionOriginName =
  | 'command'
  | 'input'
  | 'slashCommand'
  | 'dragDrop'
  | 'clipboard'
  | 'history'
  | 'api'
  | 'selection';

export type PropertyValueJson =
  | string
  | number
  | boolean
  | null
  | PropertyValueJson[]
  | { [key: string]: PropertyValueJson };

export type MarkSnapshot =
  | { type: 'bold' }
  | { type: 'italic' }
  | { type: 'underline' }
  | { type: 'strikethrough' }
  | { type: 'code' }
  | { type: 'link'; href: string; title: string | null }
  | { type: 'textColor'; color: string }
  | { type: 'highlight'; color: string };
