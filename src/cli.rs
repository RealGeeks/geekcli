//! The command tree and top-level dispatch.

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;

use crate::client::Client;
use crate::commands::{
    agent_pages, api, area_pages, auth, banners, blog_home, categories, design, featured,
    featured_areas, files, footers, guide, home_page, inspect, market_reports, nav, pages, posts,
    search, search_forms, seo, settings, sidebars, snapshot, templates, update, valuation_pages,
    Context,
};
use crate::config::{self, Config, Overrides};
use crate::error::{Error, Result};
use crate::output::{Format, Printer};

const ABOUT: &str = "The Real Geeks command line: manage a Real Geeks website's content.";
const AFTER_HELP: &str = "\
Start with `geekcli auth login --site www.example.com`, then `geekcli me`.

`geekcli guide` is the walkthrough for scripts and AI agents; `guide --list`
shows its topics and `guide <topic>` prints one, e.g. `guide html` (what the
sanitizer keeps and what breaks on a page), `guide search` (criteria the site
accepts), `guide rebrand` (every place a site's identity lives), `guide exit`.
After changing anything visible, `geekcli snapshot <path> --full` and look.

API reference: https://developers.realgeeks.com/content-api/";

#[derive(Debug, Parser)]
#[command(name = "geekcli", version, about = ABOUT, after_help = AFTER_HELP, propagate_version = true)]
pub struct Cli {
    #[command(flatten)]
    pub global: Global,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Clone, clap::Args)]
#[command(next_help_heading = "Global options")]
pub struct Global {
    /// Site domain, e.g. www.example.com
    #[arg(long, global = true, env = "GEEKCLI_SITE", value_name = "DOMAIN")]
    pub site: Option<String>,
    /// API key; overrides the stored key for the site
    #[arg(
        long,
        global = true,
        env = "GEEKCLI_API_KEY",
        hide_env_values = true,
        value_name = "KEY"
    )]
    pub api_key: Option<String>,
    /// Reach the API at this origin instead of https://<site> (local dev)
    #[arg(long, global = true, env = "GEEKCLI_BASE_URL", value_name = "URL")]
    pub base_url: Option<String>,
    /// Output format (default: table on a terminal, json when piped)
    #[arg(short = 'o', long, global = true, value_enum, value_name = "FORMAT")]
    pub output: Option<Format>,
    /// Shorthand for --output json
    #[arg(long, global = true, conflicts_with = "output")]
    pub json: bool,
    /// Print only ids
    #[arg(short = 'q', long, global = true)]
    pub quiet: bool,
    /// Skip confirmation prompts
    #[arg(short = 'y', long, global = true)]
    pub yes: bool,
    /// Log requests to stderr
    #[arg(short = 'v', long, global = true)]
    pub verbose: bool,
    /// Retries after a 429 rate limit (uploads included). Each wait prints
    /// `rate limited; retrying in Ns (attempt i of n)` on stderr
    #[arg(long, global = true, default_value_t = 3, value_name = "N")]
    pub max_retries: u32,
    /// Exit 5 after printing the result if the API returned any warnings.
    /// A write has already been applied by then
    #[arg(
        long,
        global = true,
        env = "GEEKCLI_FAIL_ON_WARNINGS",
        value_parser = clap::builder::BoolishValueParser::new()
    )]
    pub fail_on_warnings: bool,
    /// Read body and upload files even from hidden paths and credential
    /// folders (~/.ssh, ~/.aws, …), which are refused by default
    #[arg(
        long,
        global = true,
        env = crate::sources::ENV,
        value_parser = clap::builder::BoolishValueParser::new()
    )]
    pub allow_any_source: bool,
}

impl Global {
    pub fn format(&self) -> Option<Format> {
        if self.json {
            Some(Format::Json)
        } else {
            self.output
        }
    }

    pub fn overrides(&self) -> Overrides {
        Overrides {
            site: self.site.clone(),
            api_key: self.api_key.clone(),
            base_url: self.base_url.clone(),
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Sign in and manage stored site keys
    Auth(auth::AuthCommand),
    /// Show the current key and site (same as `auth status`)
    Me,
    /// Blog posts
    Posts(posts::PostsCommand),
    /// Blog categories
    Categories(categories::CategoriesCommand),
    /// The blog's landing page (title, meta, heading)
    Blog(blog_home::BlogCommand),
    /// Content pages
    Pages(pages::PagesCommand),
    /// Area (community) pages
    #[command(name = "area-pages")]
    AreaPages(area_pages::AreaPagesCommand),
    /// Agent landing pages (leads route to a CRM agent)
    #[command(name = "agent-pages")]
    AgentPages(agent_pages::AgentPagesCommand),
    /// The site's CRM agents, for --agent-id
    Agents,
    /// Market report pages (statistics and listing tables for one search)
    #[command(name = "market-reports")]
    MarketReports(market_reports::MarketReportsCommand),
    /// Home valuation landing pages ("What's your home worth?" seller lead pages)
    #[command(name = "valuation-pages")]
    ValuationPages(valuation_pages::ValuationPagesCommand),
    /// The site's home page
    #[command(name = "home-page")]
    HomePage(home_page::HomePageCommand),
    /// Page templates
    Templates(templates::TemplatesCommand),
    /// Navigation bar links
    Nav(nav::NavCommand),
    /// Sidebars and their items
    Sidebars(sidebars::SidebarsCommand),
    /// Footers (shared HTML blocks)
    Footers(footers::FootersCommand),
    /// Banners (a message strip with a button across the top of a page)
    Banners(banners::BannersCommand),
    /// Featured Pages tile groups for the anna-modern home page
    Featured(featured::FeaturedCommand),
    /// Featured areas: the footer's areas column, and alfred's Neighborhoods module
    #[command(name = "featured-areas")]
    FeaturedAreas(featured_areas::FeaturedAreasCommand),
    /// Site settings
    Settings(settings::SettingsCommand),
    /// The site's search forms: advanced search tabs and the home page search
    #[command(name = "search-forms")]
    SearchForms(search_forms::SearchFormsCommand),
    /// Google search traffic, keywords and landing pages (Search Console)
    Seo(seo::SeoCommand),
    /// Template and colour scheme, with unsaved previews
    Design(design::DesignCommand),
    /// Uploaded files (images, PDFs) on the site's media bucket
    Files(files::FilesCommand),
    /// Render a page with a local Chrome and save a PNG to look at
    Snapshot(snapshot::SnapshotArgs),
    /// Query a rendered public page through a local Chrome
    Inspect(inspect::InspectArgs),
    /// Test property-search criteria and build search links
    Search(search::SearchCommand),
    /// Call any /api/v3/ endpoint directly
    Api(api::ApiArgs),
    /// The usage guide for scripts and AI agents, whole or one topic (`guide html`)
    Guide(guide::GuideArgs),
    /// Replace this binary with the latest release (not `<resource> update`)
    #[command(visible_alias = "upgrade")]
    Update(update::UpdateArgs),
    /// Generate shell completions
    Completions {
        #[arg(value_enum)]
        shell: Shell,
    },
}

pub fn run(cli: Cli) -> Result<()> {
    let printer = Printer::new(cli.global.format(), cli.global.quiet);
    crate::sources::set_allow_any(cli.global.allow_any_source);
    let notify = !matches!(
        cli.command,
        Command::Update(_) | Command::Guide(_) | Command::Completions { .. }
    );
    let result = dispatch(cli, printer);
    if notify {
        update::notify(printer);
    }
    result
}

fn dispatch(cli: Cli, printer: Printer) -> Result<()> {
    let overrides = cli.global.overrides();

    match cli.command {
        Command::Guide(args) => guide::run(&args),
        Command::Update(args) => update::run(printer, &args),
        Command::Completions { shell } => {
            let mut cmd = Cli::command();
            clap_complete::generate(shell, &mut cmd, "geekcli", &mut std::io::stdout());
            Ok(())
        }
        Command::Auth(cmd) => {
            let mut config = Config::load()?;
            let mut env = auth::AuthEnv {
                config: &mut config,
                overrides: &overrides,
                printer,
                max_retries: cli.global.max_retries,
                verbose: cli.global.verbose,
            };
            auth::run(&mut env, cmd)
        }
        command => {
            let config = Config::load()?;
            let target = config::resolve_target(&config, &overrides)?;
            let client = Client::new(&target, cli.global.max_retries, cli.global.verbose)?;
            let ctx = Context {
                client,
                printer,
                yes: cli.global.yes,
            };
            let result = match command {
                Command::Me => auth::status(&ctx),
                Command::Posts(cmd) => posts::run(&ctx, cmd),
                Command::Categories(cmd) => categories::run(&ctx, cmd),
                Command::Blog(cmd) => blog_home::run(&ctx, cmd),
                Command::Pages(cmd) => pages::run(&ctx, cmd),
                Command::AreaPages(cmd) => area_pages::run(&ctx, cmd),
                Command::AgentPages(cmd) => agent_pages::run(&ctx, cmd),
                Command::Agents => agent_pages::agents(&ctx),
                Command::MarketReports(cmd) => market_reports::run(&ctx, cmd),
                Command::ValuationPages(cmd) => valuation_pages::run(&ctx, cmd),
                Command::HomePage(cmd) => home_page::run(&ctx, cmd),
                Command::Templates(cmd) => templates::run(&ctx, &cmd),
                Command::Search(cmd) => search::run(&ctx, cmd),
                Command::Nav(cmd) => nav::run(&ctx, cmd),
                Command::Sidebars(cmd) => sidebars::run(&ctx, cmd),
                Command::Footers(cmd) => footers::run(&ctx, cmd),
                Command::Banners(cmd) => banners::run(&ctx, cmd),
                Command::Featured(cmd) => featured::run(&ctx, cmd),
                Command::FeaturedAreas(cmd) => featured_areas::run(&ctx, cmd),
                Command::Settings(cmd) => settings::run(&ctx, cmd),
                Command::SearchForms(cmd) => search_forms::run(&ctx, cmd),
                Command::Seo(cmd) => seo::run(&ctx, cmd),
                Command::Design(cmd) => design::run(&ctx, cmd),
                Command::Files(cmd) => files::run(&ctx, cmd),
                Command::Snapshot(args) => snapshot::run(&ctx, &args),
                Command::Inspect(args) => inspect::run(&ctx, &args),
                Command::Api(args) => api::run(&ctx, &args),
                Command::Guide(_)
                | Command::Update(_)
                | Command::Completions { .. }
                | Command::Auth(_) => Ok(()),
            };
            result.map_err(|err| with_refresh_hint(err, &config, &overrides))?;
            match ctx.client.warning_count() {
                n if n > 0 && cli.global.fail_on_warnings => Err(Error::Warnings(n)),
                _ => Ok(()),
            }
        }
    }
}

/// A `--site` that matched no stored key may be the live domain of a site
/// stored before aliases were recorded; say how to record them.
pub fn with_refresh_hint(err: Error, config: &Config, overrides: &Overrides) -> Error {
    match (&err, overrides.site.as_deref()) {
        (Error::NotLoggedIn(_), Some(site)) if overrides.api_key.is_none() => {
            config.refresh_hint(site).map_or(err, Error::NotLoggedIn)
        }
        _ => err,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_tree_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn legacy_no_browser_flag_is_accepted() {
        assert!(Cli::try_parse_from(["geekcli", "auth", "login", "--no-browser"]).is_ok());
    }
}
