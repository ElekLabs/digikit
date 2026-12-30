export interface ParamDoc {
  name: string;
  text: string;
}

/** The text of one comment block. A plain comment has only `description`; a Doxygen block (`/** ... *\/`) may carry the tags. */
export interface DocComment {
  style: 'doxygen' | 'plain';
  description: string;
  params: ParamDoc[];
  returns: string | undefined;
  since: string | undefined;
  /** `@note`, `@warning` and unknown tags, as `Label: text`. */
  notes: string[];
  /** The bodies of `@see` tags: symbol names or text. */
  see: string[];
  /** The bodies of `@code` blocks. */
  examples: string[];
  /** The `@image html <story-name> "caption"` tags: the story (a name in the story manifest) and the caption that overrides its own. */
  images: ImageRef[];
}

export interface ImageRef {
  story: string;
  caption: string | undefined;
}
