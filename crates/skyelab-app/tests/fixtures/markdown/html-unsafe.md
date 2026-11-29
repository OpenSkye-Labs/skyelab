<script>alert("script")</script>

<style>body { color: red }</style>

<div onclick="alert('click')">Safe <b onmouseover="alert(1)">text</b></div>

<img src="x.png" onerror="alert('img')" alt="Alt">

<p><a href="javascript:alert('js')">js link</a> and <a href="java&#115;cript:alert(2)">encoded</a> and <a href="file:///etc/passwd">file</a> and <a>no href</a></p>

<iframe src="https://evil.example"></iframe>

<noscript>No script</noscript>

<svg><script>alert('svg')</script><text>svg text</text></svg>

<template><p>template</p></template>

<form><input value="secret"><button>Press</button><textarea>area</textarea></form>

<!--
multi line
comment -->

<!DOCTYPE html>

<?php echo 1; ?>

<![CDATA[ data ]]>

Inline <script>alert("inline")</script> and <style>p{}</style> end.
