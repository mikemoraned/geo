# web

The blog at <https://geo.houseofmoran.io>, built with [Zola](https://www.getzola.org/) 0.21.

## Previewing

Run `just preview` in `web/`. After changing `templates/anchor-link.html`, restart it.

## A post's front matter

A post is a markdown file in `content/posts/`, named for its date. Besides Zola's
[page fields](https://www.getzola.org/documentation/content/page/#front-matter), it takes these
keys under `[extra]`:

| Key | Effect |
| --- | --- |
| `header_image_url` | The image at the top of the post, and its social preview. |
| `header_image_description` | The header image's alt text. |
| `youtube_id` | A YouTube video at the top of the post. |
| `related_tags` | Tags whose other published posts are listed after the post. |

Set `updated` when a post's content changes, so the sitemap dates the edit. Set `description` for
search results and link previews, in place of the summary's first 200 characters.

## Related posts

```toml
[extra]
related_tags = ["lookout"]
```

Each named tag adds a list of the other published posts with that tag. A post without
`related_tags` lists none. The lists live in the page template, since a shortcode cannot call
Zola's taxonomy functions.

## Heading anchors

Each heading's anchor is its text, slugged: "The plan of attack" is `#the-plan-of-attack`. A `#`
link shows beside a heading on hover. `## The plan of attack {#plan}` pins the anchor to `plan`,
whatever the text. See Zola's
[anchor insertion](https://www.getzola.org/documentation/content/linking/#anchor-insertion).
