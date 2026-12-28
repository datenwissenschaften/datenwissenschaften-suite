// CodeMirror's own texts (search panel, folding, screen reader notes). `$` stands for a value it fills in.
import { EditorState } from '@codemirror/state';
import { t } from '../i18n.js';

export const emptyHint = t('Start writing…');

export const phrases = EditorState.phrases.of({
  Find: t('Find'),
  Replace: t('Replace'),
  next: t('next'),
  previous: t('previous'),
  all: t('all'),
  'match case': t('match case'),
  regexp: t('regexp'),
  'by word': t('by word'),
  replace: t('replace'),
  'replace all': t('replace all'),
  close: t('close'),
  'current match': t('current match'),
  'on line': t('on line'),
  'replaced match on line $': t('replaced match on line $'),
  'replaced $ matches': t('replaced $ matches'),
  'Go to line': t('Go to line'),
  go: t('go'),
  'Folded lines': t('Folded lines'),
  'Unfolded lines': t('Unfolded lines'),
  to: t('to'),
  'folded code': t('folded code'),
  unfold: t('unfold'),
  'Fold line': t('Fold line'),
  'Unfold line': t('Unfold line'),
  'Selection deleted': t('Selection deleted'),
  'Control character': t('Control character'),
});
