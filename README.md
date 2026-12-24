<p align="center">
  <img src="docs/images/cove.png" width="88" alt="">
</p>

<h1 align="center">Cove</h1>

<p align="center"><strong>A browser with a place for every project.</strong></p>

<p align="center">
  Give work and play their own Spaces. Open links in the right one with Air Traffic Control.<br>
  Open source. Built on Chromium. No account required.
</p>

<p align="center">
  <a href="docs/install.md#mac"><strong>Get Cove for Mac</strong></a> &nbsp; · &nbsp;
  <a href="docs/install.md#windows"><strong>Windows</strong></a> &nbsp; · &nbsp;
  <a href="docs/install.md#linux"><strong>Linux</strong></a>
</p>

![Cove on Mac with favorite sites, a Reading List folder and pinned tabs beside a mountain lake at sunset](docs/images/start-page.png)

[Air Traffic Control](#air-traffic-control) · [Spaces and Profiles](#spaces-and-profiles) · [Peek and Split View](#peek-and-split-view) · [Easels](#easels) · [Boosts and extensions](#boosts-and-extensions) · [Import from Arc](#coming-from-arc)

## Air Traffic Control

You’re planning a trip when a teammate sends you a link. Air Traffic Control can open it in Work, where you’re already signed in. Your maps and hotel tabs stay together in Travel.

Choose **Air Traffic Control → New rule** to decide where new tabs and incoming links open. Even links from the same site can go to different Spaces.

| When you open… | Send it to… |
| --- | --- |
| Your team’s projects, starting with `https://github.com/your-team/` | **Work** |
| Other links on `github.com` | **Personal** |
| Maps on `openstreetmap.org` and its subdomains | **Travel** |

Cove uses the first matching rule. Put your team’s **URL prefix** above the broader domain rule, then paste a link into **Test an incoming link** to see where it’ll go without opening the page.

For one-off links from other apps, turn on **Little Cove**. When no rule matches, the link opens in a separate pop-up window.

![Air Traffic Control sends a sample GitHub project link to the Work Space and Team profile while other GitHub links open in Personal](docs/images/link-rules.png)

## Spaces and Profiles

Switch **Spaces** to change the tabs, folders and colors in your sidebar. Assign different **Profiles** to Work and Personal to stay signed in to two accounts on the same site.

![Travel selected in Spaces with the Apricot theme, a Lake Como folder and three other Spaces named Personal, Work and Studio](docs/images/spaces.png)

- **Favorites** follow you across Spaces. Keep mail and music one click away.
- **Pinned tabs** return to their original page when you close them. Your calendar is always a click away, even after you’ve followed a meeting link.
- **Auto-archive** can tidy up inactive tabs after 12 hours, a day, a week or 30 days. Bring a page back from **Archive** or turn off auto-archiving.
- The **Command Bar** finds tabs by title or address. Try a command on Mac with ⌘T, then type `>air` and press Return to open Air Traffic Control.

## Peek and Split View

Shift-click a hotel link on Mac to **Peek** at the rooms without leaving your travel guide. Press Escape to dismiss the preview.

![A Lake Como guide stays open on the left while Peek shows La Terrazza on the right, with Open tab and Keep split in the toolbar](docs/images/peek.png)

Choose **Keep split** to stay in **Split View**. Browse room rates on the right while the guide stays open on the left. You can also right-click a saved tab and choose **Open alongside current tab**.

![Split View shows the guide beside three room rates, with both tabs in the Travel sidebar](docs/images/split-view.png)

## Easels

Turn your shortlist into a visual board. Add the hotel tab to an **Easel**, note the price and sketch a route from the ferry to lunch. Save the board in Cove or export it as a web page.

![An Easel for a weekend on Lake Como with four colorful cards and arrows connecting ferry, lunch, hotel and walking plans](docs/images/easel.png)

## Boosts and extensions

Give a favorite site a look of its own with **Boosts**. This Boost uses custom CSS to give the same article a dark background, larger type and a narrower reading column.

| Original article | With a Boost |
| :---: | :---: |
| ![The first ferry in a wide column with small text on white](docs/images/boost-off.png) | ![The first ferry with larger cream text in a narrow column on dark blue](docs/images/boost-on.png) |

<details>
<summary>See how to manage Boosts</summary>

Open **Boosts** on the site you want to change. Choose **Edit CSS**, save your style and use the Cove toolbar icon to allow it on that site. You can switch each Boost on or off for the current profile.

![The Boosts panel with site controls and the sample article’s style enabled for localhost](docs/images/boosts.png)

</details>

Pin compatible **Chrome extensions** to keep your everyday tools handy. Installation and update support vary by extension.

## Your data, your choice

- **Tracking protection** blocks selected third-party tracking scripts by default in regular windows. Add a site exception in Preferences if something breaks.
- **Device sync** uses a folder you already sync. Pair your computers, then choose when to bring over links and Easels. Cove encrypts the copies in the shared folder.

## Coming from Arc?

Choose **Import from Arc** on the Start Page. Pick your Markdown export and review the Spaces and links before adding them. Cove can also read an HTML bookmarks file. [Take the two-minute tour →](docs/README.md)

## Try the preview

[Choose your download](docs/install.md) for Apple silicon, Windows x64 or Linux x64. The screenshots show Cove on Mac with sample tabs and pages. [Features vary by platform](docs/install.md#what-to-expect). Use a test profile and keep your usual browser for sensitive accounts.

[User guide](docs/README.md) · [Report a bug](https://github.com/TheSoftFactory/cove-browser/issues/new) · [Security](SECURITY.md) · [Contribute](CONTRIBUTING.md) · [MIT license](LICENSE)
