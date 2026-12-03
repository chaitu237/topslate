//! The MCP server: the ten tools over standard input and output.
//!
//! This file only connects the protocol to what the rest of the crate already checks and runs. A
//! tool call is turned into `ToolArgs` (which refuses any field a tool does not have), then either
//! run as the real command by the `Runner` or, for the spec tools, read or written by `spec`.

use std::sync::Arc;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool as McpTool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler, ServiceExt};
use serde_json::{Value, json};

use crate::call::{CallError, Tool, ToolArgs};
use crate::execute::{Executed, ToolSpec, execute, tool_specs};
use crate::runner::Runner;

const INSTRUCTIONS: &str = "Studio turns a script into finished videos. Work on a project folder: \
`estimate` shows what the remaining paid work would cost and spends nothing; `generate` makes the \
pictures, voices and music and SPENDS THE PERSON'S MONEY; `render` writes the videos. Never guess an \
approval: call `generate` without `approve_dollars`, tell the person the price it returns, and pass \
`approve_dollars` only with an amount the person gave you. `spec_read` and `spec_write` read and \
replace the project's script. `commands` lists everything the command line can do.";

fn definition(spec: ToolSpec) -> McpTool {
    let Value::Object(schema) = spec.schema else {
        unreachable!("a tool's schema is always an object")
    };
    McpTool::new(spec.name, spec.description, Arc::new(schema))
}

fn answer(value: Value, text: String) -> CallToolResponse {
    let mut result = CallToolResult::success(vec![ContentBlock::text(text)]);
    result.structured_content = Some(value);
    result.into()
}

fn problem(text: impl Into<String>, value: Value) -> CallToolResponse {
    let mut result = CallToolResult::error(vec![ContentBlock::text(text)]);
    result.structured_content = Some(value);
    result.into()
}

fn refused(error: &CallError) -> CallToolResponse {
    let text = error.to_string();
    problem(
        text.clone(),
        json!({"error": {"code": "refused", "message": text}}),
    )
}

pub struct Server {
    runner: Arc<Runner>,
}

impl Server {
    pub fn new(runner: Runner) -> Server {
        Server {
            runner: Arc::new(runner),
        }
    }

    fn run(runner: &Runner, tool: Tool, args: &ToolArgs) -> CallToolResponse {
        match execute(runner, tool, args) {
            Ok(Executed::Done(value)) => answer(value.clone(), value.to_string()),
            Ok(Executed::NeedsApproval { estimate, message }) => answer(
                json!({"status": "needs_approval", "estimate": estimate, "message": message}),
                message,
            ),
            Ok(Executed::Failed { error }) => {
                let text = error["error"]["message"]
                    .as_str()
                    .unwrap_or("the command failed")
                    .to_string();
                problem(text, error)
            }
            Err(e) => refused(&e),
        }
    }
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("studio", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }

    // `ListToolsResult` is `#[non_exhaustive]`, so another crate cannot write it as a struct literal.
    #[allow(clippy::field_reassign_with_default)]
    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        let mut listed = ListToolsResult::default();
        listed.tools = tool_specs().into_iter().map(definition).collect();
        Ok(listed)
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let Some(tool) = Tool::from_name(&request.name) else {
            return Err(McpError::invalid_params(
                format!("there is no tool called `{}`", request.name),
                None,
            ));
        };
        let args = match ToolArgs::deserialize_checked(Value::Object(
            request.arguments.unwrap_or_default(),
        )) {
            Ok(args) => args,
            Err(e) => return Ok(refused(&e)),
        };
        let runner = self.runner.clone();
        // A command can run for minutes: it must not hold up the protocol.
        tokio::task::spawn_blocking(move || Self::run(&runner, tool, &args))
            .await
            .map_err(|e| {
                McpError::internal_error(format!("the tool stopped unexpectedly: {e}"), None)
            })
    }
}

/// Serves the tools on standard input and output until the client goes away. Everything this
/// process says about itself goes to standard error: standard output carries only protocol messages.
pub async fn serve_stdio(runner: Runner) -> Result<(), String> {
    let running = Server::new(runner)
        .serve(rmcp::transport::io::stdio())
        .await
        .map_err(|e| format!("the MCP server could not start: {e}"))?;
    running
        .waiting()
        .await
        .map_err(|e| format!("the MCP server stopped: {e}"))?;
    Ok(())
}
